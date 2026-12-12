/* SPDX-License-Identifier: MPL-2.0 */
/*
 * Glue between rcheevos' rc_client (RetroAchievements) and the Rust runtime
 * (cheevos.rs). The rcheevos structs stay here; only numbers and strings go
 * to Rust. The core process has no network: each HTTP request goes to Rust
 * (acr_cheevos_request), which hands it to the shell, and the response comes
 * back through acc_deliver.
 *
 * Threads: acc_frame and acc_idle run on the emulation thread; acc_deliver on
 * the binder one. rc_client has its own lock, and with background memory
 * reads turned off it only reads memory inside do_frame/idle.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "rc_client.h"
#include "rc_hash.h"
#include "rc_libretro.h"

/* ---- On the Rust side (cheevos.rs) ---- */

extern void acr_cheevos_request(const char *url, const char *post, const char *content_type, void *callback,
                                void *callback_data);
extern void acr_cheevos_event(int kind, uint32_t id, const char *title, const char *description, uint32_t points,
                              const char *badge, const char *extra);
extern void acr_cheevos_item(uint32_t id, const char *title, const char *description, uint32_t points, int unlocked,
                             const char *badge, const char *progress, int bucket);
extern void acr_cheevos_log(const char *message);
extern void *acr_file_open(const char *path);
extern void acr_file_seek(void *file, int64_t offset, int origin);
extern int64_t acr_file_tell(void *file);
extern size_t acr_file_read(void *file, void *buffer, size_t bytes);
extern void acr_file_close(void *file);

/* Events for the shell (the "kind" of acr_cheevos_event). */
enum {
    EV_UNLOCKED = 1,
    EV_LB_STARTED = 2,
    EV_LB_FAILED = 3,
    EV_LB_SUBMITTED = 4,
    EV_COMPLETED = 5,
    EV_GAME_LOADED = 6,
    EV_LOAD_FAILED = 7,
    EV_SERVER_ERROR = 8,
    EV_DISCONNECTED = 9,
    EV_RECONNECTED = 10,
    EV_PROGRESS = 11,
    EV_CHALLENGE_SHOW = 12,
    EV_CHALLENGE_HIDE = 13,
};

typedef void *(*get_memory_data_fn)(unsigned id);
typedef size_t (*get_memory_size_fn)(unsigned id);

static rc_client_t *g_client;
static rc_libretro_memory_regions_t g_regions;
static uint32_t g_console;
static get_memory_data_fn g_memory_data;
static get_memory_size_fn g_memory_size;

/* Copy of the memory map the core declared (SET_MEMORY_MAPS). */
static struct retro_memory_descriptor *g_descriptors;
static unsigned g_num_descriptors;
static int g_has_map;

void acc_memory_map(const struct retro_memory_map *map) {
    unsigned i;
    for (i = 0; i < g_num_descriptors; i++) free((void *)g_descriptors[i].addrspace);
    free(g_descriptors);
    g_descriptors = NULL;
    g_num_descriptors = 0;
    g_has_map = 0;
    if (!map || !map->descriptors || map->num_descriptors == 0) return;
    g_descriptors = calloc(map->num_descriptors, sizeof(*g_descriptors));
    if (!g_descriptors) return;
    memcpy(g_descriptors, map->descriptors, map->num_descriptors * sizeof(*g_descriptors));
    for (i = 0; i < map->num_descriptors; i++) {
        const char *s = map->descriptors[i].addrspace;
        g_descriptors[i].addrspace = s ? strdup(s) : NULL;
    }
    g_num_descriptors = map->num_descriptors;
    g_has_map = 1;
}

static void RC_CCONV core_memory_info(uint32_t id, rc_libretro_core_memory_info_t *info) {
    info->data = g_memory_data ? (uint8_t *)g_memory_data(id) : NULL;
    info->size = info->data && g_memory_size ? g_memory_size(id) : 0;
}

static void init_regions(void) {
    struct retro_memory_map map;
    rc_libretro_memory_destroy(&g_regions);
    map.descriptors = g_descriptors;
    map.num_descriptors = g_num_descriptors;
    rc_libretro_memory_init(&g_regions, g_has_map ? &map : NULL, core_memory_info, g_console);
}

static uint32_t RC_CCONV read_memory(uint32_t address, uint8_t *buffer, uint32_t num_bytes, rc_client_t *client) {
    (void)client;
    /* A core that only exposes its RAM after running a few frames: try again. */
    if (g_regions.count == 0) init_regions();
    return rc_libretro_memory_read(&g_regions, address, buffer, num_bytes);
}

static void RC_CCONV server_call(const rc_api_request_t *request, rc_client_server_callback_t callback,
                                 void *callback_data, rc_client_t *client) {
    (void)client;
    acr_cheevos_request(request->url, request->post_data, request->content_type, (void *)callback, callback_data);
}

void acc_deliver(void *callback, void *callback_data, int status, const char *body, size_t length) {
    rc_api_server_response_t response;
    memset(&response, 0, sizeof(response));
    response.body = body;
    response.body_length = length;
    /* No response (no network): rcheevos keeps the unlock and tries again. */
    response.http_status_code = status > 0 ? status : RC_API_SERVER_RESPONSE_RETRYABLE_CLIENT_ERROR;
    ((rc_client_server_callback_t)callback)(&response, callback_data);
}

static void RC_CCONV log_message(const char *message, const rc_client_t *client) {
    (void)client;
    acr_cheevos_log(message);
}

static void badge_of(const rc_client_achievement_t *a, int unlocked, char *buf, size_t size) {
    buf[0] = 0;
    rc_client_achievement_get_image_url(a, unlocked ? RC_CLIENT_ACHIEVEMENT_STATE_UNLOCKED : RC_CLIENT_ACHIEVEMENT_STATE_ACTIVE,
                                        buf, size);
}

static void RC_CCONV event_handler(const rc_client_event_t *e, rc_client_t *client) {
    char badge[256];
    switch (e->type) {
    case RC_CLIENT_EVENT_ACHIEVEMENT_TRIGGERED:
        badge_of(e->achievement, 1, badge, sizeof(badge));
        acr_cheevos_event(EV_UNLOCKED, e->achievement->id, e->achievement->title, e->achievement->description,
                          e->achievement->points, badge, NULL);
        break;
    case RC_CLIENT_EVENT_ACHIEVEMENT_CHALLENGE_INDICATOR_SHOW:
    case RC_CLIENT_EVENT_ACHIEVEMENT_CHALLENGE_INDICATOR_HIDE:
        badge_of(e->achievement, 0, badge, sizeof(badge));
        acr_cheevos_event(e->type == RC_CLIENT_EVENT_ACHIEVEMENT_CHALLENGE_INDICATOR_SHOW ? EV_CHALLENGE_SHOW
                                                                                       : EV_CHALLENGE_HIDE,
                          e->achievement->id, e->achievement->title, e->achievement->description,
                          e->achievement->points, badge, NULL);
        break;
    case RC_CLIENT_EVENT_ACHIEVEMENT_PROGRESS_INDICATOR_SHOW:
    case RC_CLIENT_EVENT_ACHIEVEMENT_PROGRESS_INDICATOR_UPDATE:
        badge_of(e->achievement, 0, badge, sizeof(badge));
        acr_cheevos_event(EV_PROGRESS, e->achievement->id, e->achievement->title, e->achievement->description,
                          e->achievement->points, badge, e->achievement->measured_progress);
        break;
    case RC_CLIENT_EVENT_LEADERBOARD_STARTED:
    case RC_CLIENT_EVENT_LEADERBOARD_FAILED:
    case RC_CLIENT_EVENT_LEADERBOARD_SUBMITTED:
        acr_cheevos_event(e->type == RC_CLIENT_EVENT_LEADERBOARD_STARTED  ? EV_LB_STARTED
                          : e->type == RC_CLIENT_EVENT_LEADERBOARD_FAILED ? EV_LB_FAILED
                                                                          : EV_LB_SUBMITTED,
                          e->leaderboard->id, e->leaderboard->title, e->leaderboard->description, 0, NULL,
                          e->leaderboard->tracker_value);
        break;
    case RC_CLIENT_EVENT_GAME_COMPLETED: {
        const rc_client_game_t *game = rc_client_get_game_info(client);
        acr_cheevos_event(EV_COMPLETED, game ? game->id : 0, game ? game->title : NULL, NULL, 0,
                          game ? game->badge_url : NULL, NULL);
        break;
    }
    case RC_CLIENT_EVENT_SERVER_ERROR:
        acr_cheevos_event(EV_SERVER_ERROR, e->server_error->related_id, e->server_error->api,
                          e->server_error->error_message, 0, NULL, NULL);
        break;
    case RC_CLIENT_EVENT_DISCONNECTED:
        acr_cheevos_event(EV_DISCONNECTED, 0, NULL, NULL, 0, NULL, NULL);
        break;
    case RC_CLIENT_EVENT_RECONNECTED:
        acr_cheevos_event(EV_RECONNECTED, 0, NULL, NULL, 0, NULL, NULL);
        break;
    default:
        break;
    }
}

static void RC_CCONV game_loaded(int result, const char *error, rc_client_t *client, void *userdata) {
    (void)userdata;
    if (result != RC_OK) {
        acr_cheevos_event(EV_LOAD_FAILED, (uint32_t)(-result), NULL, error, 0, NULL, NULL);
        return;
    }
    {
        const rc_client_game_t *game = rc_client_get_game_info(client);
        rc_client_user_game_summary_t s;
        char extra[64];
        memset(&s, 0, sizeof(s));
        rc_client_get_user_game_summary(client, &s);
        /* "unlocked/total points/total" for the shell to build the sentence. */
        snprintf(extra, sizeof(extra), "%u/%u %u/%u", s.num_unlocked_achievements, s.num_core_achievements,
                 s.points_unlocked, s.points_core);
        acr_cheevos_event(EV_GAME_LOADED, game ? game->id : 0, game ? game->title : NULL, NULL,
                          s.num_core_achievements, game ? game->badge_url : NULL, extra);
    }
}

static void RC_CCONV logged_in(int result, const char *error, rc_client_t *client, void *userdata) {
    (void)client;
    (void)userdata;
    if (result != RC_OK) acr_cheevos_event(EV_LOAD_FAILED, (uint32_t)(-result), NULL, error, 0, NULL, NULL);
}

static void *RC_CCONV file_open(const char *path) { return acr_file_open(path); }
static void RC_CCONV file_seek(void *f, int64_t offset, int origin) { acr_file_seek(f, offset, origin); }
static int64_t RC_CCONV file_tell(void *f) { return acr_file_tell(f); }
static size_t RC_CCONV file_read(void *f, void *buf, size_t n) { return acr_file_read(f, buf, n); }
static void RC_CCONV file_close(void *f) { acr_file_close(f); }

/*
 * Starts the achievements session for the game just loaded: logs in with the
 * token and identifies the game by its hash (of `data` if the core got the ROM
 * in memory, otherwise of the file at `path`, read by Rust). 0 if it couldn't
 * be created.
 */
int acc_start(const char *user, const char *token, int hardcore, uint32_t console_id, const char *path,
              const uint8_t *data, size_t size, get_memory_data_fn memory_data, get_memory_size_fn memory_size) {
    rc_hash_callbacks_t hash;
    if (g_client) rc_client_destroy(g_client);
    g_client = rc_client_create(read_memory, server_call);
    if (!g_client) return 0;
    g_console = console_id;
    g_memory_data = memory_data;
    g_memory_size = memory_size;
    init_regions();
    rc_client_enable_logging(g_client, RC_CLIENT_LOG_LEVEL_INFO, log_message);
    rc_client_set_event_handler(g_client, event_handler);
    rc_client_set_allow_background_memory_reads(g_client, 0);
    rc_client_set_hardcore_enabled(g_client, hardcore);
    memset(&hash, 0, sizeof(hash));
    hash.filereader.open = file_open;
    hash.filereader.seek = file_seek;
    hash.filereader.tell = file_tell;
    hash.filereader.read = file_read;
    hash.filereader.close = file_close;
    rc_client_set_hash_callbacks(g_client, &hash);
    rc_client_begin_login_with_token(g_client, user, token, logged_in, NULL);
    rc_client_begin_identify_and_load_game(g_client, console_id, path, data, size, game_loaded, NULL);
    return 1;
}

void acc_stop(void) {
    if (g_client) {
        rc_client_destroy(g_client);
        g_client = NULL;
    }
    rc_libretro_memory_destroy(&g_regions);
    memset(&g_regions, 0, sizeof(g_regions));
    g_memory_data = NULL;
    g_memory_size = NULL;
}

void acc_frame(void) {
    if (g_client) rc_client_do_frame(g_client);
}

void acc_idle(void) {
    if (g_client) rc_client_idle(g_client);
}

void acc_reset(void) {
    if (g_client) rc_client_reset(g_client);
}

/* State loaded: achievements go back to the start (without the state's progress). */
void acc_state_loaded(void) {
    if (g_client) rc_client_deserialize_progress_sized(g_client, NULL, 0);
}

int acc_hardcore(void) { return g_client ? rc_client_get_hardcore_enabled(g_client) : 0; }

/* Lists the game's achievements (acr_cheevos_item, one at a time). 0 with no game. */
int acc_list(void) {
    rc_client_achievement_list_t *list;
    uint32_t b, i;
    char badge[256];
    if (!g_client || !rc_client_is_game_loaded(g_client)) return 0;
    list = rc_client_create_achievement_list(g_client, RC_CLIENT_ACHIEVEMENT_CATEGORY_CORE,
                                             RC_CLIENT_ACHIEVEMENT_LIST_GROUPING_LOCK_STATE);
    if (!list) return 0;
    for (b = 0; b < list->num_buckets; b++) {
        const rc_client_achievement_bucket_t *bucket = &list->buckets[b];
        for (i = 0; i < bucket->num_achievements; i++) {
            const rc_client_achievement_t *a = bucket->achievements[i];
            int unlocked = a->unlocked != RC_CLIENT_ACHIEVEMENT_UNLOCKED_NONE;
            badge_of(a, unlocked, badge, sizeof(badge));
            acr_cheevos_item(a->id, a->title, a->description, a->points, unlocked, badge, a->measured_progress,
                             bucket->bucket_type);
        }
    }
    rc_client_destroy_achievement_list(list);
    return 1;
}
