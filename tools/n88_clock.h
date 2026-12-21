/*
 * S5LBox - N88 clock initialization on a fresh board.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#ifndef S5LBOX_N88_CLOCK_H
#define S5LBOX_N88_CLOCK_H
#include "s5l8920.h"

#define N88_LLB_SIZE 81920u

typedef struct {
    unsigned steps;
    unsigned mode_steps;
    unsigned pll_reads;
    uint32_t hz[28];
} n88_clock_report_t;

/* Requires the matching verified 10B500 N88 LLB and an unused board.
 * No firmware or scratch storage is retained. Discard the board on failure. */
bool n88_llb_clock_init(s5l8920_t *board, const uint8_t *image,
                        const arm_a8_config_t *config, n88_clock_report_t *report);
/* Execute the corresponding audio setup after the gate and route
 * configuration are available. On failure discard the board. */
bool n88_llb_audio_init(s5l8920_t *board, const uint8_t *image,
                        const arm_a8_config_t *config, unsigned *steps);
#endif
