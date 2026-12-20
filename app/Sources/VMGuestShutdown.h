/* S5LBox virtual power switch for iPhone OS 3.1.3.
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed. */
#ifndef S5LBOX_VM_GUEST_SHUTDOWN_H
#define S5LBOX_VM_GUEST_SHUTDOWN_H
#include "soc.h"

typedef enum {
    VM_SHUTDOWN_WAITING,
    VM_SHUTDOWN_NOTIFIED,
    VM_SHUTDOWN_HALTING,
    VM_SHUTDOWN_COMPLETE,
    VM_SHUTDOWN_UNAVAILABLE,
    VM_SHUTDOWN_TIMEOUT
} vm_shutdown_action_t;

/* Host-only, owned by the emulation thread for a single request. Never
 * serialized. Detach before releasing the machine or abandoning a request. */
typedef struct {
    s5l8900_t *machine;
    uint64_t started_ms;
    uint32_t init_proc, tag;
    vm_shutdown_action_t state;
    bool armed, queued, woke;
    s5l_pre_step_fn previous_hook;
    void *previous_context;
    uint32_t previous_targets[S5L_PRE_STEP_TARGET_MAX];
    unsigned previous_count;
    uint64_t previous_matches, previous_handled;
    s5l_wfi_host_sleep_fn previous_sleep;
    void *previous_sleep_context;
} vm_guest_shutdown_t;

void vm_guest_shutdown_init(vm_guest_shutdown_t *s, s5l8900_t *machine,
                            uint64_t now_ms);
void vm_guest_shutdown_resume(vm_guest_shutdown_t *s, uint64_t paused_ms);
vm_shutdown_action_t vm_guest_shutdown_step(vm_guest_shutdown_t *s,
                                            uint64_t now_ms);
void vm_guest_shutdown_detach(vm_guest_shutdown_t *s);
#endif
