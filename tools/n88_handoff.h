/*
 * S5LBox - N88 kernel handoff for the host interpreter.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#ifndef S5LBOX_N88_HANDOFF_H
#define S5LBOX_N88_HANDOFF_H

#include "n88_clock.h"
#include "n88_display.h"
#include "n88_nand.h"

#define N88_KERNEL_VA     UINT32_C(0x80000000)
#define N88_ARGS_PA       UINT32_C(0x41000000)
#define N88_TREE_PA       UINT32_C(0x41100000)
#define N88_TREE_CAPACITY UINT32_C(0x00010000)
#define N88_VIDEO_PA      UINT32_C(0x4fe3a000)

#define N88_PRODUCT_ID_SIZE 20u

/* Execution budget for the functional IOP cache, in 16-byte lines. */
#define N88_IOP_CACHE_LINES 4096u

/* Owner storage for optional empty result queues. No physical depth implied. */
#define N88_FMI_ECC_WORDS 8u

typedef struct {
    s5l8920_iop_t core;
    s5l8920_iop_cache_line_t lines[N88_IOP_CACHE_LINES];
    arm_status_t status;
} n88_iop_t;

/* Register 00 has no inferred power-on value. A caller can supply
 * exactly one sample or explicitly keep the first read pending. */
typedef struct {
    enum { N88_PMU0_GUARDED, N88_PMU0_PENDING, N88_PMU0_SAMPLE } mode;
    uint8_t sample;
} n88_pmu0_t;

/* External observations, independent of guest writes and PMU events. */
typedef struct {
    bool has_status, has_pins, has_control, has_reg26;
    uint8_t control, reg26;
    uint8_t saved_mask, saved[S5L8920_PMU_SAVED_COUNT];
    bool has_report;
    uint8_t report; /* External PMU 0x0e read sample for the startup report. */
    bool has_saved_name;
    uint32_t saved_name; /* PMU bytes 0x68..0x6b in wire order, first byte in bits 7:0. */
    uint32_t status;
    uint8_t pins[8];
    unsigned rail_count;
    struct { uint8_t reg, value; } rails[S5L8920_PMU_VOLTAGE_REGISTERS];
} n88_pmu_inputs_t;

/* One observed voltage byte. Reject unknown registers and duplicates. */
bool n88_pmu_add_rail(n88_pmu_inputs_t *pmu, uint8_t reg, uint8_t value);

typedef enum {
    N88_SDHC_ABSENT,
    N88_SDHC_STOPPED,
    N88_SDHC_RESET_CLOCK,
    N88_SDHC_CLOCKED
} n88_sdhc_mode_t;

typedef struct {
    s5l8920_t board;
    arm_bus_t bus;
    n88_clock_report_t clocks;
    n88_nand_report_t nand;
    unsigned audio_steps;
    n88_display_t display;
    s5l8920_swi_t swi;
    n88_iop_t *iop;
    s5l8920_fmi_t fmi[S5L8920_FMI_COUNT];
    uint32_t ecc[S5L8920_FMI_COUNT][N88_FMI_ECC_WORDS];
    s5l8920_sdhc_t sdhc;
    n88_sdhc_mode_t sdhc_mode;
    bool wait_page; /* Continue other work during an unbacked 00/30 request. */
    uint64_t page_wait_since[S5L8920_FMI_COUNT];
    uint64_t sdhc_resets, sdhc_starts;
    sst25vf080b_t spi0_flash;
    uint8_t *spi0_storage; /* Owned by this handoff, if requested. */
    bool nor_erased;
    uint64_t spi0_bytes;
    lis331dl_t accelerometer;
    ak8973_t compass;
    uint64_t i2c0_sequence, i2c0_remaining;
    n88_pmu0_t pmu0;
    n88_pmu_inputs_t pmu_inputs;
    bool pmu_setup; /* Mask and suspend writes, no inferred events. */
    bool pmu_saved; /* Retain 0x60..0x63 after individual guest writes. */
    uint64_t pmu0_sequence;
    uint64_t pmu_report_sequence;
    uint8_t pmu_name[4];
    bool pmu_name_written;
    uint8_t pmu_reg26; /* Current configuration byte, separate from the initial input. */
    uint64_t accel_transfers, compass_transfers, address_nacks;
    uint8_t unprepared[N88_TREE_CAPACITY];
    uint32_t blocked_address;
} n88_handoff_t;

/* N88 early setup table and explicit DATA observations for that state.
 * Each level is 0, 1, or 0xff (unavailable). Ordinary output latches
 * require 0xff. No synthesized pin levels are supplied by the board. */
typedef struct {
    uint8_t controls[S5L8920_GPIO_PIN_COUNT * 2u];
    uint8_t levels[S5L8920_GPIO_PIN_COUNT];
} n88_gpio_t;

/* Two banks. Each has four little-endian header words (initial config,
 * command and table-port observations, presence mask), then one optional
 * table-port sample per segment. Omitted samples must have zero storage. */
typedef struct {
    uint8_t bank[S5L8920_DART_COUNT][4u * (4u + S5L8920_DART_SEGMENTS)];
} n88_dart_inputs_t;

typedef struct {
    bool has_seed;
    uint16_t seed;
    bool empty_config;
    bool nor_erased; /* Fresh, erased pair of 4 KiB sectors below the NVRAM banks. */
    bool nor_empty_banks; /* Two copies of the fresh empty_config proxy. */
    bool sensors; /* I2C0 accelerometer and single compass. */
    bool has_trim;
    uint8_t trim[3]; /* AK8973 EEPROM 66..68 only, no default. */
    n88_pmu0_t pmu0;
    n88_pmu_inputs_t pmu_inputs;
    bool pmu_setup; /* Mask and suspend writes, no inferred events. */
    bool pmu_saved; /* Retain 0x60..0x63 after individual guest writes. */
    bool zero_backlight;
    bool no_device_keys; /* All hardware key slots unavailable. */
    bool nand_ordinary; /* Selected unchanged fields after non-toggle, non-PPN publication. */
    bool audio_routes; /* Original LLB setup with three AudioComplex channels. */
    bool has_product_id;
    uint8_t product_id[N88_PRODUCT_ID_SIZE];
    bool has_die; /* Virtual CHIPID words at offsets 8 and 12. */
    uint32_t die_low, die_high;
    bool swi_vcores; /* Publish the N88 PMU table from the virtual die. */
    bool chip_b5; /* DT chip revision 0x15, independent of the CPU revision. */
    const n88_nand_inputs_t *nand; /* Cold ID scan and publication only. */
    const uint8_t *nand_iboot; /* Matching verified iBoot for NAND discovery. */
    const n88_gpio_t *gpio; /* Borrowed only during handoff preparation. */
    const uint8_t *panel_identity; /* PINOT_PANEL_ID_BYTES for the external panel. */
    const n88_dsim_inputs_t *readback; /* Optional DSIM observations. */
    const uint8_t *display_iboot; /* Optional verified N88_IBOOT_SIZE image. */
    const uint8_t *llb; /* Verified N88_LLB_SIZE bytes for the optional clock routine. */
    const n88_dart_inputs_t *dart; /* Borrowed only during preparation. */
} n88_options_t;

/* Prepare an empty board for the N88 boot ABI using the generic A8 r3p2
 * configuration. The host must validate the firmware pair before using this
 * layout. NULL options retain all optional guards. empty_config explicitly
 * selects missing SrNm and SwBh factory records and blank NVRAM variables.
 * The caller owns a zero-initialized, address-stable object.
 * Failure never publishes a partially initialized machine. */
bool n88_handoff_init(n88_handoff_t *guest, const uint8_t *tree, size_t tree_size,
                      const n88_options_t *options);
void n88_handoff_free(n88_handoff_t *guest);

/* Optional cold NOR discovery. Requires early GPIO and gate programming.
 * No array bytes are available unless nor_empty_banks supplied them. */
bool n88_spi0_attach(n88_handoff_t *guest);

/* Optional powered SWI controller with no regulator receiver. */
bool n88_swi_attach(n88_handoff_t *guest);

/* Optional ARMv4T I/O processor. The kernel supplies the reset pulse,
 * firmware, RAM mapping and run command. */
bool n88_iop_attach(n88_handoff_t *guest);

/* Optional pair of cold flash controllers. ecc selects empty result
 * queues and unknown pending latches. No page media or event source. */
bool n88_fmi_attach(n88_handoff_t *guest, bool ecc);

/* Optional cold SDIO host. Controller reset and internal clock
 * progress use explicit functional inputs, independent of reads. */
bool n88_sdhc_attach(n88_handoff_t *guest, n88_sdhc_mode_t mode);

typedef enum {
    N88_TICK_OK,
    N88_TICK_TIMEBASE,
    N88_TICK_SPI0,
    N88_TICK_I2C0,
    N88_TICK_DISPLAY,
    N88_TICK_SWI,
    N88_TICK_IOP,
    N88_TICK_FMI,
    N88_TICK_SDHC
} n88_tick_result_t;

/* Deliver one 24 MHz tick to the board and any attached device. A device
 * refusal leaves the timebase advanced and stops the host run. */
n88_tick_result_t n88_handoff_tick(n88_handoff_t *guest);

#endif
