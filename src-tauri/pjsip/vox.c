/* Flat shim over pjsua, see vox.h. All functions except the callbacks run on the Rust SIP engine thread. */
#include <pjsua-lib/pjsua.h>
#include <windows.h>
#include <rnnoise.h>
#include "vox.h"

#ifndef VOX_VERSION
#define VOX_VERSION "0.0.0"
#endif

static vox_event_cb g_cb;
static pj_pool_t *g_pool;
static pjmedia_port *g_beep_port;
static pjsua_conf_port_id g_beep_slot = PJSUA_INVALID_ID;
static pjmedia_port *g_key_port;
static pjsua_conf_port_id g_key_slot = PJSUA_INVALID_ID;
/* Local ringback: Asterisk sends 180 Ringing without SDP, so an outgoing call hears nothing unless we play it. */
static pjmedia_port *g_ringback_port;
static pjsua_conf_port_id g_ringback_slot = PJSUA_INVALID_ID;
static int g_ringback[PJSUA_MAX_CALLS];
/* Microphone denoiser: mic path 0 -> dn -> call. */
static pjmedia_port *g_dn_port;
static pjsua_conf_port_id g_dn_slot = PJSUA_INVALID_ID;
static volatile LONG g_denoise_on = 1;
/* Per call: capture stays disconnected from the call, including across the re-INVITEs of hold/resume. */
static int g_muted[PJSUA_MAX_CALLS];

/* PJSIP asserts when an unregistered thread calls into it; audio and foreign threads may reach the callbacks. */
static void ensure_thread_registered(void)
{
    static __declspec(thread) pj_thread_desc desc;
    pj_thread_t *thread;
    if (!pj_thread_is_registered())
        pj_thread_register("vox", desc, &thread);
}

static void emit(int kind, int acc, int call, int code, int state, const char *text, const char *remote, const char *ext)
{
    vox_event ev;
    ensure_thread_registered();
    if (!g_cb)
        return;
    ev.kind = kind;
    ev.acc = acc;
    ev.call = call;
    ev.code = code;
    ev.state = state;
    ev.text = text;
    ev.remote = remote;
    ev.ext = ext;
    g_cb(&ev);
}

static void on_reg_state2(pjsua_acc_id acc_id, pjsua_reg_info *info)
{
    struct pjsip_regc_cbparam *p = info->cbparam;
    int active = p->status == PJ_SUCCESS && p->code / 100 == 2 && p->expiration > 0;
    emit(VOX_EV_REG, acc_id, -1, p->code, active, NULL, NULL, NULL);
}

static void on_incoming_call(pjsua_acc_id acc_id, pjsua_call_id call_id, pjsip_rx_data *rdata)
{
    pjsua_call_info ci;
    char remote[256];
    PJ_UNUSED_ARG(rdata);
    g_muted[call_id] = 0;
    if (pjsua_call_get_info(call_id, &ci) != PJ_SUCCESS)
        return;
    pj_ansi_snprintf(remote, sizeof(remote), "%.*s", (int)ci.remote_info.slen, ci.remote_info.ptr);
    emit(VOX_EV_INCOMING, acc_id, call_id, 0, 0, NULL, remote, NULL);
}

static void ringback_start(pjsua_call_id call_id)
{
    pjmedia_tone_desc tone;
    int i;
    if (g_ringback[call_id] || g_ringback_slot == PJSUA_INVALID_ID)
        return;
    g_ringback[call_id] = 1;
    for (i = 0; i < PJSUA_MAX_CALLS; i++)
        if (i != call_id && g_ringback[i])
            return; /* already playing for another call */
    pj_bzero(&tone, sizeof(tone));
    tone.freq1 = 440; /* French ringback: 440 Hz, 1.5 s on, 3.5 s off */
    tone.on_msec = 1500;
    tone.off_msec = 3500;
    pjmedia_tonegen_stop(g_ringback_port);
    if (pjmedia_tonegen_play(g_ringback_port, 1, &tone, PJMEDIA_TONEGEN_LOOP) == PJ_SUCCESS)
        pjsua_conf_connect(g_ringback_slot, 0);
}

static void ringback_stop(pjsua_call_id call_id)
{
    int i;
    if (!g_ringback[call_id])
        return;
    g_ringback[call_id] = 0;
    for (i = 0; i < PJSUA_MAX_CALLS; i++)
        if (g_ringback[i])
            return;
    pjsua_conf_disconnect(g_ringback_slot, 0); /* lets the idle sound device close */
    pjmedia_tonegen_stop(g_ringback_port);
}

#define VOX_BUSY_BEEPS 3
#define VOX_BUSY_MSEC 250 /* on, then as long off */

/* Disconnects the busy tone once over. Still busy: a ringback took the generator over, ringback_stop disconnects it. */
static void busy_tone_done(void *data)
{
    int i;
    PJ_UNUSED_ARG(data);
    if (g_ringback_slot == PJSUA_INVALID_ID)
        return;
    for (i = 0; i < PJSUA_MAX_CALLS; i++)
        if (g_ringback[i])
            return;
    if (pjmedia_tonegen_is_busy(g_ringback_port))
        pjsua_schedule_timer2(&busy_tone_done, NULL, VOX_BUSY_MSEC);
    else
        pjsua_conf_disconnect(g_ringback_slot, 0); /* lets the idle sound device close */
}

/* Rejected or busy outgoing call: French busy tone (440 Hz, 0.25 s on, 0.25 s off), 3 beeps, on the ringback generator. */
static void busy_tone_play(void)
{
    pjmedia_tone_desc tones[VOX_BUSY_BEEPS];
    int i;
    if (g_ringback_slot == PJSUA_INVALID_ID)
        return;
    for (i = 0; i < PJSUA_MAX_CALLS; i++)
        if (g_ringback[i])
            return; /* another call is ringing back */
    pj_bzero(tones, sizeof(tones));
    for (i = 0; i < VOX_BUSY_BEEPS; i++) {
        tones[i].freq1 = 440;
        tones[i].on_msec = VOX_BUSY_MSEC;
        tones[i].off_msec = VOX_BUSY_MSEC;
    }
    pjmedia_tonegen_stop(g_ringback_port);
    if (pjmedia_tonegen_play(g_ringback_port, VOX_BUSY_BEEPS, tones, 0) == PJ_SUCCESS && pjsua_conf_connect(g_ringback_slot, 0) == PJ_SUCCESS)
        pjsua_schedule_timer2(&busy_tone_done, NULL, VOX_BUSY_BEEPS * VOX_BUSY_MSEC * 2 + 200);
}

/* The disconnecting call is still counted as active during its DISCONNECTED callback. */
static int other_call_active(pjsua_call_id call_id)
{
    pjsua_call_id ids[PJSUA_MAX_CALLS];
    unsigned i, count = PJ_ARRAY_SIZE(ids);
    if (pjsua_enum_calls(ids, &count) != PJ_SUCCESS)
        return 0;
    for (i = 0; i < count; i++)
        if (ids[i] != call_id && pjsua_call_is_active(ids[i]))
            return 1;
    return 0;
}

static void on_call_state(pjsua_call_id call_id, pjsip_event *e)
{
    pjsua_call_info ci;
    PJ_UNUSED_ARG(e);
    if (pjsua_call_get_info(call_id, &ci) != PJ_SUCCESS)
        return;
    /* 180 without early media: play it locally. 183 with SDP brings the server's own tone through on_call_media_state. */
    if (ci.state == PJSIP_INV_STATE_EARLY && ci.role == PJSIP_ROLE_UAC && ci.last_status == 180 && ci.media_status == PJSUA_CALL_MEDIA_NONE)
        ringback_start(call_id);
    else if (ci.state >= PJSIP_INV_STATE_CONNECTING)
        ringback_stop(call_id);
    /* 486 Busy Here, 600 Busy Everywhere, 603 Decline; 487 (we cancelled) stays silent. */
    if (ci.state == PJSIP_INV_STATE_DISCONNECTED && ci.role == PJSIP_ROLE_UAC && (ci.last_status == 486 || ci.last_status == 600 || ci.last_status == 603))
        busy_tone_play();
    if (ci.state == PJSIP_INV_STATE_DISCONNECTED && g_beep_slot != PJSUA_INVALID_ID)
        pjsua_conf_disconnect(g_beep_slot, 0); /* lets the sound device close once no call is left */
    if (ci.state == PJSIP_INV_STATE_DISCONNECTED && g_dn_slot != PJSUA_INVALID_ID && !other_call_active(call_id))
        pjsua_conf_disconnect(0, g_dn_slot); /* same, but kept for a call still alive (a consult ending, the first call held) */
    emit(VOX_EV_CALL_STATE, ci.acc_id, call_id, ci.last_status, ci.state, NULL, NULL, NULL);
}

static void on_call_media_state(pjsua_call_id call_id)
{
    pjsua_call_info ci;
    if (pjsua_call_get_info(call_id, &ci) != PJ_SUCCESS)
        return;
    if (ci.media_status != PJSUA_CALL_MEDIA_NONE)
        ringback_stop(call_id); /* early media replaces the local ringback */
    if (ci.media_status == PJSUA_CALL_MEDIA_ACTIVE) {
        /* Connecting to slot 0 opens the sound device: a failure here means no usable headset or speakers.
           0 -> dn even when muted, so the denoiser hears continuous audio; a repeated connect (re-INVITE) is a no-op. */
        pj_status_t st = pjsua_conf_connect(ci.conf_slot, 0);
        if (st == PJ_SUCCESS)
            st = pjsua_conf_connect(0, g_dn_slot);
        if (st == PJ_SUCCESS && !g_muted[call_id])
            st = pjsua_conf_connect(g_dn_slot, ci.conf_slot);
        /* Held first: it clears the call's error in the UI state, which must not wipe the audio error. */
        emit(VOX_EV_HELD, ci.acc_id, call_id, 0, 0, NULL, NULL, NULL);
        if (st != PJ_SUCCESS)
            emit(VOX_EV_MEDIA_ERROR, ci.acc_id, call_id, st, 0, "call.audioUnavailable", NULL, NULL);
    } else if (ci.media_status == PJSUA_CALL_MEDIA_LOCAL_HOLD) {
        emit(VOX_EV_HELD, ci.acc_id, call_id, 0, 1, NULL, NULL, NULL);
    } else if (ci.media_status == PJSUA_CALL_MEDIA_REMOTE_HOLD) {
        /* Remote hold is not our hold: our flag stays off. Speaker only, so the remote music on hold is heard. */
        pj_status_t st = pjsua_conf_connect(ci.conf_slot, 0);
        emit(VOX_EV_HELD, ci.acc_id, call_id, 0, 0, NULL, NULL, NULL);
        if (st != PJ_SUCCESS)
            emit(VOX_EV_MEDIA_ERROR, ci.acc_id, call_id, st, 0, "call.audioUnavailable", NULL, NULL);
    } else if (ci.media_status == PJSUA_CALL_MEDIA_ERROR || (ci.media_status == PJSUA_CALL_MEDIA_NONE && ci.state == PJSIP_INV_STATE_CONFIRMED)) {
        emit(VOX_EV_MEDIA_ERROR, ci.acc_id, call_id, 0, 0, "call.audioError", NULL, NULL);
    }
}

static void on_call_transfer_status(pjsua_call_id call_id, int st_code, const pj_str_t *st_text, pj_bool_t final, pj_bool_t *p_cont)
{
    PJ_UNUSED_ARG(st_text);
    PJ_UNUSED_ARG(p_cont);
    /* Only the final status (subscription terminated): a provisional NOTIFY can already carry a 2xx sipfrag. */
    if (final)
        emit(VOX_EV_TRANSFER, -1, call_id, st_code, 0, NULL, NULL, NULL);
}

/* Every NOTIFY of a dialog-event subscription changes (or refreshes) its state: forward the raw body, parsed in Rust. */
static void on_buddy_evsub_dlg_event_state(pjsua_buddy_id buddy_id, pjsip_evsub *sub, pjsip_event *e)
{
    pjsip_rx_data *rdata;
    pjsip_msg_body *body;
    pjsua_buddy_info bi;
    char uri[256] = "";
    char *text;
    PJ_UNUSED_ARG(sub);
    if (e->type != PJSIP_EVENT_TSX_STATE || e->body.tsx_state.type != PJSIP_EVENT_RX_MSG || pjsip_method_cmp(&e->body.tsx_state.tsx->method, pjsip_get_notify_method()) != 0)
        return;
    rdata = e->body.tsx_state.src.rdata;
    body = rdata->msg_info.msg->body;
    /* The body is not NUL-terminated in the packet buffer. */
    text = (char *)pj_pool_alloc(rdata->tp_info.pool, body ? body->len + 1 : 1);
    if (body)
        pj_memcpy(text, body->data, body->len);
    text[body ? body->len : 0] = '\0';
    /* The URI lets Rust drop a NOTIFY queued for a buddy id that was since reused for another extension. */
    if (pjsua_buddy_get_info(buddy_id, &bi) == PJ_SUCCESS)
        pj_ansi_snprintf(uri, sizeof(uri), "%.*s", (int)bi.uri.slen, bi.uri.ptr);
    else
        PJ_LOG(2, ("vox", "BLF NOTIFY on buddy %d: no buddy info, the engine will drop it", buddy_id));
    emit(VOX_EV_BLF, -1, buddy_id, 0, 0, text, uri, NULL);
}

/* Message-summary NOTIFY, from the account's MWI subscription or unsolicited (Asterisk sends both kinds): forward the raw body, parsed in Rust. */
static void on_mwi_info(pjsua_acc_id acc_id, pjsua_mwi_info *mwi_info)
{
    pjsip_msg_body *body = mwi_info->rdata->msg_info.msg->body;
    /* The body is not NUL-terminated in the packet buffer. */
    char *text = (char *)pj_pool_alloc(mwi_info->rdata->tp_info.pool, body ? body->len + 1 : 1);
    if (body)
        pj_memcpy(text, body->data, body->len);
    text[body ? body->len : 0] = '\0';
    emit(VOX_EV_MWI, acc_id, -1, 0, 0, text, NULL, NULL);
}

void vox_denoise_frame(void *state, pj_int16_t *samples, unsigned count, int on)
{
    float buf[480];
    unsigned i, j;
    if (!on)
        return;
    for (i = 0; i + 480 <= count; i += 480) {
        for (j = 0; j < 480; j++)
            buf[j] = samples[i + j];
        rnnoise_process_frame((DenoiseState *)state, buf, buf);
        for (j = 0; j < 480; j++)
            samples[i + j] = (pj_int16_t)(buf[j] > 32767.f ? 32767 : buf[j] < -32768.f ? -32768 : buf[j]);
    }
}

#define VOX_DN_SAMPLES 960 /* 20 ms at 48 kHz, the bridge ptime: 2 RNNoise frames */

typedef struct dn_port {
    pjmedia_port base;
    pj_pool_t *pool;
    DenoiseState *st;
    pj_int16_t buf[VOX_DN_SAMPLES];
} dn_port;

/* Media thread. A frame put here comes back out of get_frame on the next bridge tick. */
static pj_status_t dn_put_frame(pjmedia_port *port, pjmedia_frame *frame)
{
    dn_port *dn = (dn_port *)port;
    if (frame->type == PJMEDIA_FRAME_TYPE_AUDIO && frame->size == sizeof(dn->buf)) {
        pj_memcpy(dn->buf, frame->buf, sizeof(dn->buf));
        vox_denoise_frame(dn->st, dn->buf, VOX_DN_SAMPLES, g_denoise_on != 0);
    } else {
        pj_bzero(dn->buf, sizeof(dn->buf)); /* idle heart-beat: nothing to denoise */
    }
    return PJ_SUCCESS;
}

static pj_status_t dn_get_frame(pjmedia_port *port, pjmedia_frame *frame)
{
    dn_port *dn = (dn_port *)port;
    pj_memcpy(frame->buf, dn->buf, sizeof(dn->buf));
    frame->size = sizeof(dn->buf);
    frame->type = PJMEDIA_FRAME_TYPE_AUDIO;
    return PJ_SUCCESS;
}

/* Runs once the bridge dropped its reference (the removal is queued to the media thread), so never under a put_frame. */
static pj_status_t dn_on_destroy(pjmedia_port *port)
{
    dn_port *dn = (dn_port *)port;
    rnnoise_destroy(dn->st);
    pj_pool_release(dn->pool);
    return PJ_SUCCESS;
}

/* Own pool, freed by dn_on_destroy, which may run after release_tones has freed g_pool. */
static pj_status_t create_denoise(void)
{
    pj_str_t name = pj_str("denoise");
    pj_pool_t *pool = pjsua_pool_create("vox-dn", 4096, 1024);
    dn_port *dn;
    pj_status_t st;
    if (!pool)
        return PJ_ENOMEM;
    dn = PJ_POOL_ZALLOC_T(pool, dn_port);
    dn->pool = pool;
    dn->st = rnnoise_create(NULL);
    if (!dn->st) {
        pj_pool_release(pool);
        return PJ_ENOMEM;
    }
    pjmedia_port_info_init(&dn->base.info, &name, PJMEDIA_SIG_CLASS_PORT_AUD('D', 'N'), 48000, 1, 16, VOX_DN_SAMPLES);
    dn->base.put_frame = &dn_put_frame;
    dn->base.get_frame = &dn_get_frame;
    dn->base.on_destroy = &dn_on_destroy;
    /* On failure vox_init fails and pjsua_destroy frees the pool with its factory. */
    st = pjmedia_port_init_grp_lock(&dn->base, pool, NULL);
    if (st != PJ_SUCCESS) {
        rnnoise_destroy(dn->st);
        return st;
    }
    g_dn_port = &dn->base;
    return pjsua_conf_add_port(pool, g_dn_port, &g_dn_slot);
}

static void release_denoise(void)
{
    if (g_dn_slot != PJSUA_INVALID_ID)
        pjsua_conf_remove_port(g_dn_slot);
    if (g_dn_port)
        pjmedia_port_destroy(g_dn_port);
    g_dn_slot = PJSUA_INVALID_ID;
    g_dn_port = NULL;
}

static pj_status_t create_tonegen(const char *label, unsigned clock_rate, unsigned ptime, unsigned options, pjmedia_port **port, pjsua_conf_port_id *slot)
{
    pj_str_t name = pj_str((char *)label);
    pj_status_t st = pjmedia_tonegen_create2(g_pool, &name, clock_rate, 1, clock_rate * ptime / 1000, 16, options, port);
    if (st != PJ_SUCCESS)
        return st;
    return pjsua_conf_add_port(g_pool, *port, slot);
}

/* Waiting beep, keypad tone and ringback generators, connected to the playback slot on demand (the ringtone plays in Rust, ring.rs). */
static pj_status_t create_tones(unsigned clock_rate, unsigned ptime)
{
    pj_status_t st;
    g_pool = pjsua_pool_create("vox", 1000, 1000);
    if (!g_pool)
        return PJ_ENOMEM;
    st = create_tonegen("beep", clock_rate, ptime, 0, &g_beep_port, &g_beep_slot);
    if (st == PJ_SUCCESS)
        st = create_tonegen("keys", clock_rate, ptime, 0, &g_key_port, &g_key_slot);
    return st == PJ_SUCCESS ? create_tonegen("ringback", clock_rate, ptime, 0, &g_ringback_port, &g_ringback_slot) : st;
}

static void release_tones(void)
{
    if (g_ringback_slot != PJSUA_INVALID_ID)
        pjsua_conf_remove_port(g_ringback_slot);
    if (g_ringback_port)
        pjmedia_port_destroy(g_ringback_port);
    g_ringback_slot = PJSUA_INVALID_ID;
    g_ringback_port = NULL;
    pj_bzero(g_ringback, sizeof(g_ringback));
    if (g_key_slot != PJSUA_INVALID_ID)
        pjsua_conf_remove_port(g_key_slot);
    if (g_key_port)
        pjmedia_port_destroy(g_key_port);
    g_key_slot = PJSUA_INVALID_ID;
    g_key_port = NULL;
    if (g_beep_slot != PJSUA_INVALID_ID)
        pjsua_conf_remove_port(g_beep_slot);
    if (g_beep_port)
        pjmedia_port_destroy(g_beep_port);
    if (g_pool)
        pj_pool_release(g_pool);
    g_beep_slot = PJSUA_INVALID_ID;
    g_beep_port = NULL;
    g_pool = NULL;
}

/* VOX_NULL_AUDIO=1. Win32 lookup, not getenv: the CRT keeps its own copy and misses variables set later by Rust's std::env::set_var. */
static int null_audio_requested(void)
{
    char value[8];
    DWORD n = GetEnvironmentVariableA("VOX_NULL_AUDIO", value, sizeof(value));
    return n == 1 && value[0] == '1';
}

int vox_init(vox_event_cb cb, unsigned port)
{
    pjsua_config cfg;
    pjsua_logging_config log;
    pjsua_media_config media;
    pjsua_transport_config tcfg;
    pj_status_t st;

    /* Keep test and app output clean: nothing on the console, even before pjsua_init applies the log config. */
    pj_log_set_level(0);
    st = pjsua_create();
    if (st != PJ_SUCCESS)
        return st;

    pjsua_config_default(&cfg);
    cfg.thread_cnt = 1;
    cfg.max_calls = 4;
    cfg.user_agent = pj_str("Voxophone/" VOX_VERSION);
    cfg.cb.on_reg_state2 = &on_reg_state2;
    cfg.cb.on_incoming_call = &on_incoming_call;
    cfg.cb.on_call_state = &on_call_state;
    cfg.cb.on_call_media_state = &on_call_media_state;
    cfg.cb.on_call_transfer_status = &on_call_transfer_status;
    cfg.cb.on_buddy_evsub_dlg_event_state = &on_buddy_evsub_dlg_event_state;
    cfg.cb.on_mwi_info = &on_mwi_info; /* enable_unsolicited_mwi is on by default */

    pjsua_logging_config_default(&log);
    log.console_level = 0;
    log.level = 0;

    pjsua_media_config_default(&media);

    g_cb = cb;
    st = pjsua_init(&cfg, &log, &media);
    if (st == PJ_SUCCESS) {
        pjsua_transport_config_default(&tcfg);
        tcfg.port = port;
        st = pjsua_transport_create(PJSIP_TRANSPORT_UDP, &tcfg, NULL);
    }
    if (st == PJ_SUCCESS)
        st = pjsua_start();
    /* Tests run without a sound card (nothing plays in the dev PC's headset). */
    if (st == PJ_SUCCESS && null_audio_requested())
        st = pjsua_set_null_snd_dev();
    if (st == PJ_SUCCESS)
        st = create_tones(media.clock_rate, media.audio_frame_ptime);
    if (st == PJ_SUCCESS)
        st = create_denoise();
    if (st != PJ_SUCCESS)
        vox_destroy();
    return st;
}

int vox_destroy(void)
{
    pj_status_t st;
    release_denoise();
    release_tones();
    /* No network: an unreachable server must not delay exit. Unregistration is sent before, by vox_remove_account. */
    st = pjsua_destroy2(PJSUA_DESTROY_NO_NETWORK);
    g_cb = NULL;
    return st;
}

int vox_add_account(const char *display, const char *user, const char *auth_user, const char *password, const char *server, int *out_acc)
{
    pjsua_acc_config ac;
    pjsua_acc_id id;
    char uri[512], reg[256], name[128];
    unsigned i, n = 0;
    pj_status_t st;

    /* Quotes would break the quoted display name. */
    for (i = 0; display && display[i] && n < sizeof(name) - 1; i++)
        if (display[i] != '"' && display[i] != '\\')
            name[n++] = display[i];
    name[n] = '\0';
    if (n)
        pj_ansi_snprintf(uri, sizeof(uri), "\"%s\" <sip:%s@%s>", name, user, server);
    else
        pj_ansi_snprintf(uri, sizeof(uri), "<sip:%s@%s>", user, server);
    pj_ansi_snprintf(reg, sizeof(reg), "sip:%s", server);

    pjsua_acc_config_default(&ac);
    ac.id = pj_str(uri);
    ac.reg_uri = pj_str(reg);
    ac.reg_timeout = 300;
    ac.reg_retry_interval = 60; /* pjsua waits 300 s by default after a failed registration */
    ac.cred_count = 1;
    ac.cred_info[0].realm = pj_str("*");
    ac.cred_info[0].scheme = pj_str("digest");
    ac.cred_info[0].username = pj_str((char *)(auth_user && *auth_user ? auth_user : user));
    ac.cred_info[0].data_type = PJSIP_CRED_DATA_PLAIN_PASSWD;
    ac.cred_info[0].data = pj_str((char *)password);
    ac.mwi_enabled = PJ_TRUE; /* SUBSCRIBE to message-summary, refreshed by pjsua (mwi_expires keeps its 3600 s default) */

    /* pjsua_acc_add copies every string. */
    st = pjsua_acc_add(&ac, PJ_TRUE, &id);
    if (st == PJ_SUCCESS && out_acc)
        *out_acc = id;
    return st;
}

int vox_remove_account(int acc)
{
    /* Sends the un-REGISTER without waiting for the answer. */
    return pjsua_acc_del(acc);
}

int vox_reregister_all(void)
{
    pjsua_acc_id ids[PJSUA_MAX_ACC];
    unsigned i, count = PJ_ARRAY_SIZE(ids);
    pj_status_t st = pjsua_enum_accs(ids, &count);
    for (i = 0; st == PJ_SUCCESS && i < count; i++)
        st = pjsua_acc_set_registration(ids[i], PJ_TRUE);
    return st;
}

int vox_hangup_all(void)
{
    pjsua_call_hangup_all();
    return PJ_SUCCESS;
}

int vox_snd_is_active(void)
{
    return pjsua_snd_is_active() ? 1 : 0;
}

int vox_call_count(void)
{
    return (int)pjsua_call_get_count();
}

int vox_audio_dev_count(void)
{
    return (int)pjmedia_aud_dev_count();
}

int vox_audio_dev_info(int idx, char *name, int len, int *in_ch, int *out_ch)
{
    pjmedia_aud_dev_info info;
    pj_status_t st = pjmedia_aud_dev_get_info(idx, &info);
    if (st != PJ_SUCCESS)
        return st;
    pj_ansi_snprintf(name, len, "%s", info.name);
    *in_ch = (int)info.input_count;
    *out_ch = (int)info.output_count;
    return PJ_SUCCESS;
}

int vox_set_audio_devs(int capture_idx, int playback_idx)
{
    if (null_audio_requested())
        return PJ_SUCCESS; /* tests stay on the null device */
    return pjsua_set_snd_dev(capture_idx < 0 ? PJMEDIA_AUD_DEFAULT_CAPTURE_DEV : capture_idx, playback_idx < 0 ? PJMEDIA_AUD_DEFAULT_PLAYBACK_DEV : playback_idx);
}

int vox_set_levels(float capture, float playback)
{
    /* rx = from the port into the bridge (sound device capture), tx = from the bridge to the port (playback).
       Kept by the bridge across sound device changes. */
    pj_status_t st = pjsua_conf_adjust_rx_level(0, capture);
    return st == PJ_SUCCESS ? pjsua_conf_adjust_tx_level(0, playback) : st;
}

int vox_make_call(int acc, const char *uri, int *out_call)
{
    pj_str_t target = pj_str((char *)uri);
    pjsua_call_id id;
    pj_status_t st = pjsua_call_make_call(acc, &target, NULL, NULL, NULL, &id);
    if (st == PJ_SUCCESS) {
        g_muted[id] = 0;
        if (out_call)
            *out_call = id;
    }
    return st;
}

int vox_answer(int call, int code)
{
    return pjsua_call_answer(call, (unsigned)code, NULL, NULL);
}

int vox_hangup(int call)
{
    return pjsua_call_hangup(call, 0, NULL, NULL);
}

int vox_hold(int call, int on)
{
    return on ? pjsua_call_set_hold(call, NULL) : pjsua_call_reinvite(call, PJSUA_CALL_UNHOLD, NULL);
}

int vox_mute(int call, int on)
{
    /* The call's conf port is looked up each time: it changes when media is renegotiated. */
    pjsua_call_info ci;
    pj_status_t st;
    if (call < 0 || call >= PJSUA_MAX_CALLS || !pjsua_call_is_active(call))
        return PJ_EINVAL;
    st = pjsua_call_get_info(call, &ci);
    if (st != PJ_SUCCESS)
        return st;
    g_muted[call] = !!on;
    /* No media yet, or on hold (the mic is not connected then): on_call_media_state honours g_muted once the call is active. */
    if (ci.conf_slot == PJSUA_INVALID_ID || ci.media_status != PJSUA_CALL_MEDIA_ACTIVE)
        return PJ_SUCCESS;
    return on ? pjsua_conf_disconnect(g_dn_slot, ci.conf_slot) : pjsua_conf_connect(g_dn_slot, ci.conf_slot);
}

int vox_set_denoise(int on)
{
    InterlockedExchange(&g_denoise_on, on ? 1 : 0);
    return PJ_SUCCESS;
}

int vox_dtmf(int call, const char *digits)
{
    pj_str_t d = pj_str((char *)digits);
    return pjsua_call_dial_dtmf(call, &d);
}

int vox_play_waiting_beep(void)
{
    pjmedia_tone_desc tones[2];
    unsigned i;
    pj_status_t st;
    if (g_beep_slot == PJSUA_INVALID_ID)
        return PJ_EINVALIDOP;
    pj_bzero(tones, sizeof(tones));
    for (i = 0; i < 2; i++) {
        tones[i].freq1 = 440;
        tones[i].on_msec = 150;
        tones[i].off_msec = 150;
    }
    pjmedia_tonegen_stop(g_beep_port);
    st = pjmedia_tonegen_play(g_beep_port, 2, tones, 0);
    if (st == PJ_SUCCESS)
        st = pjsua_conf_connect(g_beep_slot, 0);
    return st;
}

#define VOX_KEY_TONE_MSEC 120

/* Disconnects the keypad tone once it is over, so the idle sound device can close. Still busy (a newer key, or a sound
   device slow to open): checks again later. */
static void key_tone_done(void *data)
{
    PJ_UNUSED_ARG(data);
    if (g_key_slot == PJSUA_INVALID_ID)
        return;
    if (pjmedia_tonegen_is_busy(g_key_port))
        pjsua_schedule_timer2(&key_tone_done, NULL, VOX_KEY_TONE_MSEC);
    else
        pjsua_conf_disconnect(g_key_slot, 0);
}

int vox_play_key_tone(char digit)
{
    pjmedia_tone_digit d;
    pj_status_t st;
    if (g_key_slot == PJSUA_INVALID_ID)
        return PJ_EINVALIDOP;
    pj_bzero(&d, sizeof(d));
    d.digit = digit;
    d.on_msec = VOX_KEY_TONE_MSEC;
    pjmedia_tonegen_stop(g_key_port);
    /* Default digit map = DTMF; an unknown digit fails with PJMEDIA_RTP_EINDTMF. */
    st = pjmedia_tonegen_play_digits(g_key_port, 1, &d, 0);
    if (st == PJ_SUCCESS)
        st = pjsua_conf_connect(g_key_slot, 0);
    if (st == PJ_SUCCESS)
        st = pjsua_schedule_timer2(&key_tone_done, NULL, VOX_KEY_TONE_MSEC + 200);
    return st;
}

int vox_xfer(int call, const char *uri)
{
    pj_str_t dest = pj_str((char *)uri);
    return pjsua_call_xfer(call, &dest, NULL);
}

int vox_xfer_replaces(int call, int dest_call)
{
    /* No "Require: replaces" in the Refer-To: the server may not list it although it handles Replaces. */
    return pjsua_call_xfer_replaces(call, dest_call, PJSUA_XFER_NO_REQUIRE_REPLACES, NULL);
}

int vox_watch(int acc, const char *uri, int *out_buddy)
{
    pjsua_buddy_config bc;
    pjsua_buddy_id id;
    pj_status_t st;
    pjsua_buddy_config_default(&bc);
    bc.uri = pj_str((char *)uri);
    bc.subscribe_dlg_event = PJ_TRUE; /* SUBSCRIBE Event: dialog, Accept: application/dialog-info+xml */
    bc.acc_id = acc;
    /* pjsua_buddy_add copies the URI. */
    st = pjsua_buddy_add(&bc, &id);
    if (st == PJ_SUCCESS && out_buddy)
        *out_buddy = id;
    return st;
}

int vox_unwatch(int buddy)
{
    return pjsua_buddy_del(buddy);
}
