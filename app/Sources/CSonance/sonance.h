// sonance.h — C API for sonance-core.
// All actions: sn_command(engine, "name", "{json args}", &result).
// All state:   sn_query(engine, "state" | "catalog" | "history" | ..., args, &result).
// Free every returned string with sn_string_free.
#ifndef SONANCE_H
#define SONANCE_H
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct SnEngine SnEngine;

SnEngine *sn_engine_new(void);
void sn_engine_free(SnEngine *e);

int32_t sn_command(SnEngine *e, const char *name, const char *json_args, char **result);
int32_t sn_query(SnEngine *e, const char *name, const char *json_args, char **result);
char *sn_last_error(SnEngine *e);
void sn_string_free(char *s);

void sn_waveform(SnEngine *e, uint64_t track_id, int32_t channel, double t0,
                 double seconds_per_pixel, int32_t width,
                 float *out_min, float *out_max, float *out_rms);
void sn_spectrogram(SnEngine *e, uint64_t track_id, int32_t channel, double t0,
                    double seconds_per_pixel, int32_t width, int32_t height, float *out);
void sn_transport(SnEngine *e, double *out6, float *meters4);

#ifdef __cplusplus
}
#endif
#endif
