/* Flat shim over pjsua, see vox.h. All functions except the callbacks run on the Rust SIP engine thread. */
#include <pjsua-lib/pjsua.h>
#include "vox.h"

#ifndef VOX_VERSION
#define VOX_VERSION "0.0.0"
#endif

static vox_event_cb g_cb;
static pj_pool_t *g_pool;
static pjmedia_port *g_ring_port;
static pjsua_conf_port_id g_ring_slot = PJSUA_INVALID_ID;
static int g_ring_on;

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
    if (pjsua_call_get_info(call_id, &ci) != PJ_SUCCESS)
        return;
    pj_ansi_snprintf(remote, sizeof(remote), "%.*s", (int)ci.remote_info.slen, ci.remote_info.ptr);
    emit(VOX_EV_INCOMING, acc_id, call_id, 0, 0, NULL, remote, NULL);
}

static void on_call_state(pjsua_call_id call_id, pjsip_event *e)
{
    pjsua_call_info ci;
    PJ_UNUSED_ARG(e);
    if (pjsua_call_get_info(call_id, &ci) != PJ_SUCCESS)
        return;
    emit(VOX_EV_CALL_STATE, ci.acc_id, call_id, ci.last_status, ci.state, NULL, NULL, NULL);
}

static void on_call_media_state(pjsua_call_id call_id)
{
    pjsua_call_info ci;
    if (pjsua_call_get_info(call_id, &ci) != PJ_SUCCESS)
        return;
    if (ci.media_status == PJSUA_CALL_MEDIA_ACTIVE) {
        pjsua_conf_connect(ci.conf_slot, 0);
        pjsua_conf_connect(0, ci.conf_slot);
    } else if (ci.media_status == PJSUA_CALL_MEDIA_ERROR) {
        emit(VOX_EV_MEDIA_ERROR, ci.acc_id, call_id, 0, 0, "media error", NULL, NULL);
    }
}

static void on_call_transfer_status(pjsua_call_id call_id, int st_code, const pj_str_t *st_text, pj_bool_t final, pj_bool_t *p_cont)
{
    PJ_UNUSED_ARG(st_text);
    PJ_UNUSED_ARG(final);
    PJ_UNUSED_ARG(p_cont);
    emit(VOX_EV_TRANSFER, -1, call_id, st_code, 0, NULL, NULL, NULL);
}

static pj_status_t create_ring(unsigned clock_rate, unsigned ptime)
{
    pj_str_t name = pj_str("ring");
    pjmedia_tone_desc tone;
    pj_status_t st;

    g_pool = pjsua_pool_create("vox", 1000, 1000);
    if (!g_pool)
        return PJ_ENOMEM;
    st = pjmedia_tonegen_create2(g_pool, &name, clock_rate, 1, clock_rate * ptime / 1000, 16, PJMEDIA_TONEGEN_LOOP, &g_ring_port);
    if (st != PJ_SUCCESS)
        return st;
    pj_bzero(&tone, sizeof(tone));
    tone.freq1 = 425;
    tone.on_msec = 1000;
    tone.off_msec = 4000;
    st = pjmedia_tonegen_play(g_ring_port, 1, &tone, PJMEDIA_TONEGEN_LOOP);
    if (st != PJ_SUCCESS)
        return st;
    return pjsua_conf_add_port(g_pool, g_ring_port, &g_ring_slot);
}

static void release_ring(void)
{
    if (g_ring_slot != PJSUA_INVALID_ID)
        pjsua_conf_remove_port(g_ring_slot);
    if (g_ring_port)
        pjmedia_port_destroy(g_ring_port);
    if (g_pool)
        pj_pool_release(g_pool);
    g_ring_slot = PJSUA_INVALID_ID;
    g_ring_port = NULL;
    g_pool = NULL;
    g_ring_on = 0;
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
    if (st == PJ_SUCCESS)
        st = create_ring(media.clock_rate, media.audio_frame_ptime);
    if (st != PJ_SUCCESS)
        vox_destroy();
    return st;
}

int vox_destroy(void)
{
    pj_status_t st;
    release_ring();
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
    ac.cred_count = 1;
    ac.cred_info[0].realm = pj_str("*");
    ac.cred_info[0].scheme = pj_str("digest");
    ac.cred_info[0].username = pj_str((char *)(auth_user && *auth_user ? auth_user : user));
    ac.cred_info[0].data_type = PJSIP_CRED_DATA_PLAIN_PASSWD;
    ac.cred_info[0].data = pj_str((char *)password);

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
    return pjsua_set_snd_dev(capture_idx < 0 ? PJMEDIA_AUD_DEFAULT_CAPTURE_DEV : capture_idx, playback_idx < 0 ? PJMEDIA_AUD_DEFAULT_PLAYBACK_DEV : playback_idx);
}

int vox_ring(int on)
{
    pj_status_t st;
    if (g_ring_slot == PJSUA_INVALID_ID)
        return PJ_EINVALIDOP;
    if (!!on == g_ring_on)
        return PJ_SUCCESS;
    if (on) {
        pjmedia_tonegen_rewind(g_ring_port);
        st = pjsua_conf_connect(g_ring_slot, 0);
    } else {
        st = pjsua_conf_disconnect(g_ring_slot, 0);
    }
    if (st == PJ_SUCCESS)
        g_ring_on = !!on;
    return st;
}

/* implemented in Task 8 */
int vox_make_call(int acc, const char *uri, int *out_call) { PJ_UNUSED_ARG(acc); PJ_UNUSED_ARG(uri); PJ_UNUSED_ARG(out_call); return PJ_ENOTSUP; }
int vox_answer(int call, int code) { PJ_UNUSED_ARG(call); PJ_UNUSED_ARG(code); return PJ_ENOTSUP; }
int vox_hangup(int call) { PJ_UNUSED_ARG(call); return PJ_ENOTSUP; }
int vox_hold(int call, int on) { PJ_UNUSED_ARG(call); PJ_UNUSED_ARG(on); return PJ_ENOTSUP; }
int vox_mute(int call, int on) { PJ_UNUSED_ARG(call); PJ_UNUSED_ARG(on); return PJ_ENOTSUP; }
int vox_dtmf(int call, const char *digits) { PJ_UNUSED_ARG(call); PJ_UNUSED_ARG(digits); return PJ_ENOTSUP; }
int vox_play_waiting_beep(void) { return PJ_ENOTSUP; }

/* implemented in Task 9 */
int vox_xfer(int call, const char *uri) { PJ_UNUSED_ARG(call); PJ_UNUSED_ARG(uri); return PJ_ENOTSUP; }
int vox_xfer_replaces(int call, int dest_call) { PJ_UNUSED_ARG(call); PJ_UNUSED_ARG(dest_call); return PJ_ENOTSUP; }

/* implemented in Task 10 */
int vox_watch(int acc, const char *uri, int *out_buddy) { PJ_UNUSED_ARG(acc); PJ_UNUSED_ARG(uri); PJ_UNUSED_ARG(out_buddy); return PJ_ENOTSUP; }
int vox_unwatch(int buddy) { PJ_UNUSED_ARG(buddy); return PJ_ENOTSUP; }
