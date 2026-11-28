// Shim-internal setup hooks, called from main.cpp only.
#pragma once

extern "C" {
void svs_log_open(const char *root);
void svs_power_start(void);
void svs_input_start(void);
void svs_net_start(void);
/* Reopens slot.log behind fd 2 (svs_logs_resumed). Returns 0 if the old
 * handle still answered, else the negative errno it gave. */
int svs_stderr_reopen(void);
}
