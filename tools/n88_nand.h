/*
 * S5LBox - N88 NAND discovery and device-tree publication.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#ifndef S5LBOX_N88_NAND_H
#define S5LBOX_N88_NAND_H

#include "s5l8920.h"

#define N88_NAND_WORDS 25u

/* Each bank has eight chip-select responses followed by the bus sample
 * with no selected chip. All responses are eight bytes, in wire order. */
typedef struct {
    uint8_t id[2][9][8];
} n88_nand_inputs_t;

typedef struct {
    uint32_t offset[N88_NAND_WORDS], value[N88_NAND_WORDS];
    unsigned steps, irqs, resets[2], reads[2];
} n88_nand_report_t;

/* Execute the 10B500 cold discovery and disk property producer on a
 * disposable board. The caller verifies the LLB, iBoot and tree first.
 * Only validated property stores and counts survive successful discovery.
 * No writes to the supplied images and no retained storage on failure. */
bool n88_nand_discover(const n88_nand_inputs_t *inputs, const uint8_t *iboot,
                       const uint8_t *llb, const uint8_t *tree, size_t length,
                       const arm_a8_config_t *config, n88_nand_report_t *report);

#endif
