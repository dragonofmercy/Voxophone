/* Flat C shim over pjsua: the Rust side declares these by hand (no bindgen). Every function returns 0 or a pj_status_t. */
#ifndef VOX_H
#define VOX_H

enum vox_event_kind {
    VOX_EV_REG = 1,      /* acc, code (SIP status), state (1 = registration active) */
    VOX_EV_INCOMING = 2, /* acc, call, remote */
    VOX_EV_CALL_STATE = 3, /* call, state (pjsip_inv_state), code */
    VOX_EV_MEDIA_ERROR = 4, /* call, text */
    VOX_EV_TRANSFER = 5, /* call, code */
    VOX_EV_BLF = 6,      /* call = buddy id from vox_watch, remote = its URI, text (raw NOTIFY body, may be empty) */
    VOX_EV_HELD = 7,     /* call, state (1 = held by us, 0 = active or held by the remote) */
    VOX_EV_MWI = 8,      /* acc, text (raw message-summary NOTIFY body, RFC 3842, may be empty) */
    VOX_EV_PRESENCE = 9  /* call = buddy id from vox_watch (presence), remote = its URI, state (1 open, 0 closed, -1 unknown) */
};

typedef struct vox_event {
    int kind;
    int acc;
    int call;
    int code;
    int state;
    const char *text;
    const char *remote;
    const char *ext;
} vox_event;

/* Strings in the event are valid only during the callback. Called from PJSIP threads, registered with pj_thread_register by the shim. */
typedef void (*vox_event_cb)(const vox_event *ev);

int vox_init(vox_event_cb cb, unsigned port);
int vox_destroy(void);
int vox_add_account(const char *display, const char *user, const char *auth_user, const char *password, const char *server, int *out_acc);
int vox_remove_account(int acc);
int vox_reregister_all(void);
int vox_make_call(int acc, const char *uri, int *out_call);
int vox_answer(int call, int code);
int vox_hangup(int call);
int vox_hangup_all(void);
int vox_hold(int call, int on);
int vox_mute(int call, int on);
int vox_dtmf(int call, const char *digits);
int vox_xfer(int call, const char *uri);
int vox_xfer_replaces(int call, int dest_call);
/* Dialog-event (BLF) subscription through account acc, or presence when presence is set (pjsua allows one per buddy);
   pjsua refreshes it and re-subscribes after a termination. */
int vox_watch(int acc, const char *uri, int presence, int *out_buddy);
/* Unsubscribes (without waiting for the answer) and frees the buddy; call before removing its account. */
int vox_unwatch(int buddy);
int vox_audio_dev_count(void);
int vox_audio_dev_info(int idx, char *name, int len, int *in_ch, int *out_ch);
int vox_set_audio_devs(int capture_idx, int playback_idx);
int vox_play_waiting_beep(void);
/* Short local DTMF tone of a keypad key ('0'-'9', '*', '#') in the playback device; nothing is sent to the remote. */
int vox_play_key_tone(char digit);
/* Call audio levels on the sound device slot 0 of the bridge, 1.0 = unchanged, 0 = silent, above 1 boosts (clipped):
   capture = what the microphone sends into calls, playback = everything the bridge plays (calls and the waiting beep). */
int vox_set_levels(float capture, float playback);
/* Microphone noise suppression (RNNoise), on at start; applies at once, during a call too. Always succeeds. */
int vox_set_denoise(int on);
/* Denoises count samples (48 kHz mono, count a multiple of 480) in place with an RNNoise DenoiseState; on == 0 leaves them untouched. */
void vox_denoise_frame(void *state, pj_int16_t *samples, unsigned count, int on);
/* Number of calls still alive (used to bound the shutdown wait). */
int vox_call_count(void);
/* 1 while a real sound device is open (always 0 with the null device of VOX_NULL_AUDIO=1). */
int vox_snd_is_active(void);

#endif
