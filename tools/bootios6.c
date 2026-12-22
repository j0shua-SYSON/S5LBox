/*
 * S5LBox - opt-in iPhone2,1 10B500 host kernel entry.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#include "n88_handoff.h"
#include "macho.h"
#include "sha256.h"

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define KERNEL_SIZE 11821056u
#define TREE_SIZE 57856u
#define PRODUCT_ID_OFFSET 0x2a834u
#define GPIO_TABLE_OFFSET 0x295acu

typedef struct {
    const char *iboot;
    const char *gpio_levels;
    const char *llb;
    const char *dart;
    const char *readback;
    const char *panel;
    const char *nand;
    bool spi0, dsim, swi, iop, fmi, ecc, wait_page;
    n88_sdhc_mode_t sdhc;
} input_paths_t;

static const uint8_t kernel_hash[IOS3_SHA256_DIGEST_SIZE] = {
    0xec, 0x47, 0x87, 0xac, 0x01, 0x25, 0x67, 0xf9,
    0xc1, 0x0b, 0xa2, 0xd5, 0xab, 0x61, 0x10, 0x58,
    0x54, 0x5b, 0xce, 0x7e, 0x17, 0xcd, 0x95, 0xef,
    0x31, 0x0e, 0xba, 0x94, 0xbf, 0xca, 0x9b, 0x78
};
static const uint8_t tree_hash[IOS3_SHA256_DIGEST_SIZE] = {
    0x66, 0x08, 0xeb, 0xa1, 0x0d, 0x4a, 0x10, 0x86,
    0xa4, 0xd3, 0xf5, 0xd2, 0x99, 0xb8, 0xb9, 0x58,
    0x2b, 0xcb, 0x27, 0x26, 0x22, 0x06, 0x15, 0x2e,
    0xa4, 0x02, 0x9c, 0xa1, 0xa2, 0x57, 0x18, 0xad
};

static const uint8_t iboot_hash[IOS3_SHA256_DIGEST_SIZE] = {
    0xef, 0x52, 0x7a, 0xd3, 0xd1, 0x31, 0xcc, 0x22,
    0x0c, 0x73, 0xf9, 0xe1, 0xdd, 0x3a, 0xe0, 0x6a,
    0xcf, 0xd4, 0x46, 0x3f, 0x3c, 0xdb, 0x60, 0xac,
    0x71, 0x7a, 0xad, 0xf8, 0xf0, 0x9e, 0x03, 0x1c
};

static const uint8_t llb_hash[IOS3_SHA256_DIGEST_SIZE] = {
    0x98, 0xc5, 0x3b, 0x33, 0x92, 0x23, 0xe3, 0x8c,
    0x5b, 0xc0, 0x70, 0x03, 0xc5, 0x31, 0xd8, 0x4c,
    0x0b, 0xfc, 0x2f, 0xa3, 0x31, 0x99, 0x20, 0x59,
    0x11, 0x75, 0xd0, 0x72, 0x70, 0xc4, 0x30, 0xa5
};

static uint8_t *read_exact(const char *path, size_t size) {
    FILE *f = fopen(path, "rb");
    if (!f) return NULL;
    uint8_t *data = malloc(size);
    bool ok = data && fread(data, 1, size, f) == size && fgetc(f) == EOF && !ferror(f);
    if (fclose(f) || !ok) {
        free(data);
        return NULL;
    }
    return data;
}

/* Authenticate exactly the bytes we will load, without rereading the files. */
static uint8_t *read_image(const char *path, size_t size, const uint8_t *expected) {
    uint8_t *data = read_exact(path, size);
    uint8_t digest[IOS3_SHA256_DIGEST_SIZE];
    if (!data || !ios3_sha256(data, size, digest) ||
        memcmp(digest, expected, sizeof digest)) {
        free(data);
        return NULL;
    }
    return data;
}

static bool load_kernel(n88_handoff_t *g, const uint8_t *image) {
    macho_t m;
    if (macho_parse(image, KERNEL_SIZE, &m) != MACHO_OK ||
        m.cpusubtype != 9 || m.filetype != MH_EXECUTE || !m.has_entry ||
        m.entry != 0x80086084u || m.segment_count != 8) return false;
    const macho_segment_t *code = macho_segment(&m, "__TEXT");
    if (!code || m.entry < code->vmaddr ||
        (uint64_t)m.entry + 4 > (uint64_t)code->vmaddr + code->filesize) return false;

    /* File extents and filesize <= vmsize were checked by macho_parse.
     * Every destination must precede the handoff area. The board was just
     * allocated, so zero-fill tails and gaps are already clear. */
    for (unsigned i = 0; i < m.segment_count; ++i) {
        const macho_segment_t *s = &m.segments[i];
        if (s->vmaddr < N88_KERNEL_VA || (uint64_t)s->vmaddr + s->vmsize >
            (uint64_t)N88_KERNEL_VA + (N88_ARGS_PA - S5L8920_RAM_BASE)) return false;
        for (unsigned j = 0; j < i; ++j) {
            const macho_segment_t *t = &m.segments[j];
            if (s->vmsize && t->vmsize && s->vmaddr < t->vmaddr + t->vmsize &&
                t->vmaddr < s->vmaddr + s->vmsize) return false;
        }
    }
    for (unsigned i = 0; i < m.segment_count; ++i) {
        const macho_segment_t *s = &m.segments[i];
        if (s->filesize && !s5l8920_load(&g->board, S5L8920_RAM_BASE + (s->vmaddr - N88_KERNEL_VA),
                                         image + s->fileoff, s->filesize)) return false;
    }
    g->board.cpu.r[15] = S5L8920_RAM_BASE + (m.entry - N88_KERNEL_VA);
    return true;
}

static bool decimal(const char *s, uint64_t limit, uint64_t *out) {
    uint64_t v = 0;
    if (!*s) return false;
    while (*s) {
        if (*s < '0' || *s > '9') return false;
        unsigned digit = (unsigned)(*s++ - '0');
        if (v > (limit - digit) / 10) return false;
        v = 10 * v + digit;
    }
    *out = v;
    return true;
}

static int run(n88_handoff_t *g, uint64_t budget) {
    arm_cpu_t *cpu = &g->board.cpu;
    uint64_t steps = 0;
    unsigned phase = 0;
    arm_status_t status = ARM_OK;
    const char *stop = "step-limit";
    while (steps < budget) {
        uint64_t before = cpu->cycles;
        status = arm_step(cpu);
        if (status != ARM_OK) {
            stop = g->blocked_address ? "unprepared-field" :
                   g->board.bus_failure.reason ? "board-access" :
                   status == ARM_UNDEFINED ? "unsupported-instruction" : "cpu-stop";
            break;
        }
        ++steps;
        /* Explicit functional schedule from 600 MHz / 24 MHz. Charge only
         * actual interpreter progression, including interrupt entry. */
        phase += (unsigned)(cpu->cycles - before);
        if (phase >= 25) {
            n88_tick_result_t tick = n88_handoff_tick(g);
            if (tick != N88_TICK_OK) {
                stop = tick == N88_TICK_SPI0 ? "spi0-stop" :
                       tick == N88_TICK_I2C0 ? "i2c0-stop" :
                       tick == N88_TICK_DISPLAY ? "display-stop" :
                       tick == N88_TICK_SWI ? "swi-stop" :
                       tick == N88_TICK_IOP ? "iop-stop" :
                       tick == N88_TICK_SDHC ? "sdhc-stop" :
                       tick == N88_TICK_FMI ? "fmi-stop" : "timebase-stop";
                break;
            }
            phase -= 25;
        }
    }
    printf("stop=%s steps=%" PRIu64 " pc=%08" PRIx32 " cpsr=%08" PRIx32
           " status=%u ticks=%" PRIu64 "\n",
           stop, steps, cpu->r[15], cpu->cpsr, (unsigned)status, g->board.timebase_ticks);
    if (g->blocked_address)
        printf("unprepared-pa=%08" PRIx32 "\n", g->blocked_address);
    if (g->board.bus_failure.reason) {
        const s5l8920_bus_failure_t *f = &g->board.bus_failure;
        printf("bus-reason=%u %s pa=%08" PRIx32 " size=%u value=%08" PRIx32 "\n",
               (unsigned)f->reason, f->write ? "write" : "read", f->address, f->size, f->value);
    }
    return !strcmp(stop, "step-limit") ? 0 : 3;
}

static bool parse_options(int argc, char **argv, uint64_t *steps, n88_options_t *options,
                          input_paths_t *paths) {
    if (argc < 6 || strcmp(argv[1], "--generic-a8-r3p2") || strcmp(argv[2], "--steps") ||
        !decimal(argv[3], UINT64_MAX, steps) || !*steps) return false;
    for (int i = 4; i < argc - 2; ++i) {
        if (!strcmp(argv[i], "--seed") && !options->has_seed && i + 1 < argc - 2) {
            uint64_t seed;
            if (!decimal(argv[++i], UINT16_MAX, &seed)) return false;
            options->has_seed = true;
            options->seed = (uint16_t)seed;
        } else if (!strcmp(argv[i], "--empty-config") && !options->empty_config) {
            options->empty_config = true;
        } else if (!strcmp(argv[i], "--nor-empty-banks") && !options->nor_empty_banks) {
            options->nor_empty_banks = true;
        } else if (!strcmp(argv[i], "--nor-erased-pair") && !options->nor_erased) {
            options->nor_erased = true;
        } else if (!strcmp(argv[i], "--chip-b5") && !options->chip_b5) {
            options->chip_b5 = true;
        } else if (!strcmp(argv[i], "--virtual-die") && !options->has_die && i + 2 < argc - 2) {
            uint64_t low, high;
            if (!decimal(argv[++i], UINT32_MAX, &low) || !decimal(argv[++i], UINT32_MAX, &high))
                return false;
            options->has_die = true;
            options->die_low = (uint32_t)low;
            options->die_high = (uint32_t)high;
        } else if (!strcmp(argv[i], "--swi-vcores") && !options->swi_vcores) {
            options->swi_vcores = true;
        } else if (!strcmp(argv[i], "--zero-backlight") && !options->zero_backlight) {
            options->zero_backlight = true;
        } else if (!strcmp(argv[i], "--iboot-dsim") && !paths->dsim) {
            paths->dsim = true;
        } else if (!strcmp(argv[i], "--no-device-keys") && !options->no_device_keys) {
            options->no_device_keys = true;
        } else if (!strcmp(argv[i], "--llb-audio") && !options->audio_routes) {
            options->audio_routes = true;
        } else if (!strcmp(argv[i], "--nand-ordinary") && !options->nand_ordinary) {
            options->nand_ordinary = true;
        } else if (!strcmp(argv[i], "--pmu-setup") && !options->pmu_setup) {
            options->pmu_setup = true;
        } else if (!strcmp(argv[i], "--pmu-saved") && !options->pmu_saved) {
            options->pmu_saved = true;
        } else if (!strcmp(argv[i], "--pmu-report") && !options->pmu_inputs.has_report &&
                   i + 1 < argc - 2) {
            uint64_t report;
            if (!decimal(argv[++i], UINT8_MAX, &report)) return false;
            options->pmu_inputs.has_report = true;
            options->pmu_inputs.report = (uint8_t)report;
        } else if (!strcmp(argv[i], "--pmu-saved-name") && !options->pmu_inputs.has_saved_name &&
                   i + 1 < argc - 2) {
            uint64_t name;
            if (!decimal(argv[++i], UINT32_MAX, &name)) return false;
            options->pmu_inputs.has_saved_name = true;
            options->pmu_inputs.saved_name = (uint32_t)name;
        } else if (!strcmp(argv[i], "--pmu-gp") && i + 2 < argc - 2) {
            uint64_t reg, byte;
            if (!decimal(argv[++i], UINT8_MAX, &reg) || !decimal(argv[++i], UINT8_MAX, &byte) ||
                reg < S5L8920_PMU_SAVED_REGISTER ||
                reg >= S5L8920_PMU_SAVED_REGISTER + S5L8920_PMU_SAVED_COUNT) return false;
            unsigned index = (unsigned)reg - S5L8920_PMU_SAVED_REGISTER;
            if (options->pmu_inputs.saved_mask & (1u << index)) return false;
            options->pmu_inputs.saved_mask |= (uint8_t)(1u << index);
            options->pmu_inputs.saved[index] = (uint8_t)byte;
        } else if (!strcmp(argv[i], "--pmu-rail") && i + 2 < argc - 2) {
            uint64_t reg, byte;
            if (!decimal(argv[++i], UINT8_MAX, &reg) || !decimal(argv[++i], UINT8_MAX, &byte) ||
                !n88_pmu_add_rail(&options->pmu_inputs, (uint8_t)reg, (uint8_t)byte)) return false;
        } else if (!strcmp(argv[i], "--pmu-control") && !options->pmu_inputs.has_control &&
                   i + 1 < argc - 2) {
            uint64_t value;
            if (!decimal(argv[++i], UINT8_MAX, &value)) return false;
            options->pmu_inputs.has_control = true;
            options->pmu_inputs.control = (uint8_t)value;
        } else if (!strcmp(argv[i], "--pmu-reg-0x26") && !options->pmu_inputs.has_reg26 &&
                   i + 1 < argc - 2) {
            uint64_t value;
            if (!decimal(argv[++i], UINT8_MAX, &value)) return false;
            options->pmu_inputs.has_reg26 = true;
            options->pmu_inputs.reg26 = (uint8_t)value;
        } else if (!strcmp(argv[i], "--pmu-status") && !options->pmu_inputs.has_status &&
                   i + 1 < argc - 2) {
            uint64_t value;
            if (!decimal(argv[++i], UINT32_MAX, &value)) return false;
            options->pmu_inputs.has_status = true;
            options->pmu_inputs.status = (uint32_t)value;
        } else if (!strcmp(argv[i], "--pmu-pins") && !options->pmu_inputs.has_pins &&
                   i + 2 < argc - 2) {
            for (unsigned j = 0; j < 2; ++j) {
                uint64_t word;
                if (!decimal(argv[++i], UINT32_MAX, &word)) return false;
                for (unsigned k = 0; k < 4; ++k)
                    options->pmu_inputs.pins[4 * j + k] = (uint8_t)(word >> (8 * k));
            }
            options->pmu_inputs.has_pins = true;
        } else if (!strcmp(argv[i], "--pmu-reg0") && !options->pmu0.mode && i + 1 < argc - 2) {
            const char *value = argv[++i];
            if (!strcmp(value, "pending")) {
                options->pmu0.mode = N88_PMU0_PENDING;
            } else {
                uint64_t byte;
                if (!decimal(value, UINT8_MAX, &byte)) return false;
                options->pmu0.mode = N88_PMU0_SAMPLE;
                options->pmu0.sample = (uint8_t)byte;
            }
        } else if (!strcmp(argv[i], "--sdhc") && !paths->sdhc && i + 1 < argc - 2) {
            const char *mode = argv[++i];
            if (!strcmp(mode, "stopped")) paths->sdhc = N88_SDHC_STOPPED;
            else if (!strcmp(mode, "reset")) paths->sdhc = N88_SDHC_RESET_CLOCK;
            else if (!strcmp(mode, "clocked")) paths->sdhc = N88_SDHC_CLOCKED;
            else return false;
        } else if (!strcmp(argv[i], "--fmi") && !paths->fmi) {
            paths->fmi = true;
        } else if (!strcmp(argv[i], "--fmi-ecc") && !paths->ecc) {
            paths->ecc = true;
        } else if (!strcmp(argv[i], "--wait-page") && !paths->wait_page) {
            paths->wait_page = true;
        } else if (!strcmp(argv[i], "--iop") && !paths->iop) {
            paths->iop = true;
        } else if (!strcmp(argv[i], "--swi-idle") && !paths->swi) {
            paths->swi = true;
        } else if (!strcmp(argv[i], "--spi0-sst") && !paths->spi0) {
            paths->spi0 = true;
        } else if (!strcmp(argv[i], "--i2c0-sensors") && !options->sensors) {
            options->sensors = true;
        } else if (!strcmp(argv[i], "--compass-trim") && !options->has_trim && i + 3 < argc - 2) {
            for (unsigned j = 0; j < 3; ++j) {
                uint64_t x;
                if (!decimal(argv[++i], UINT8_MAX, &x)) return false;
                options->trim[j] = (uint8_t)x;
            }
            options->has_trim = true;
        } else {
            const char **path;
            if (!strcmp(argv[i], "--iboot")) path = &paths->iboot;
            else if (!strcmp(argv[i], "--gpio-levels")) path = &paths->gpio_levels;
            else if (!strcmp(argv[i], "--llb-clocks")) path = &paths->llb;
            else if (!strcmp(argv[i], "--dart-inputs")) path = &paths->dart;
            else if (!strcmp(argv[i], "--dsim-readback")) path = &paths->readback;
            else if (!strcmp(argv[i], "--pinot-id")) path = &paths->panel;
            else if (!strcmp(argv[i], "--nand-ids")) path = &paths->nand;
            else return false;
            if (*path || i + 1 >= argc - 2 || !*argv[i + 1] ||
                !strncmp(argv[i + 1], "--", 2)) return false;
            *path = argv[++i];
        }
    }
    return (!options->swi_vcores || options->has_die) &&
           ((!paths->gpio_levels && !options->sensors) || paths->iboot) &&
           (!paths->spi0 || (paths->gpio_levels && paths->llb)) &&
           ((!paths->dsim && !paths->nand) || (paths->iboot && paths->llb)) &&
           (!options->nand_ordinary || paths->nand) &&
           (!paths->ecc || paths->fmi) &&
           (!paths->wait_page || paths->ecc) &&
           (!options->has_trim || options->sensors) &&
           (!options->pmu0.mode || options->sensors) &&
           (!options->pmu_setup || options->pmu0.mode == N88_PMU0_SAMPLE) &&
           (!options->pmu_saved || options->pmu_setup) &&
           (!options->pmu_inputs.has_report || options->pmu_setup) &&
           (!options->pmu_inputs.saved_mask || options->pmu_saved) &&
           (!options->pmu_inputs.has_saved_name || options->pmu_saved) &&
           (!options->pmu_inputs.rail_count || options->pmu_setup) &&
           (!options->pmu_inputs.has_control || options->pmu_setup) &&
           (!options->pmu_inputs.has_reg26 || options->pmu_setup) &&
           (!options->pmu_inputs.has_status || options->pmu_setup) &&
           (!options->pmu_inputs.has_pins || options->pmu_inputs.has_status) &&
           (!paths->readback || paths->dsim) &&
           ((!paths->swi && !paths->iop && !paths->fmi && !paths->sdhc &&
             !options->audio_routes && !options->no_device_keys) ||
            paths->llb) &&
           (!paths->panel || (paths->gpio_levels && paths->readback)) &&
           (!options->nor_erased || options->nor_empty_banks) &&
           (!options->nor_empty_banks || (paths->spi0 && options->empty_config));
}

int main(int argc, char **argv) {
    uint64_t steps;
    n88_options_t options = {0};
    input_paths_t paths = {0};
    if (!parse_options(argc, argv, &steps, &options, &paths)) {
        fputs("Usage: bootios6 --generic-a8-r3p2 --steps N [--seed N] [--empty-config] [--chip-b5] [--virtual-die LOW HIGH [--swi-vcores]] "
              "[--zero-backlight] [--iboot FILE [--gpio-levels FILE]] "
              "[--llb-clocks FILE [--llb-audio]] [--dart-inputs FILE] [--spi0-sst] [--swi-idle] "
              "[--no-device-keys] [--iop] [--fmi [--fmi-ecc [--wait-page]]] "
              "[--sdhc stopped|reset|clocked] "
              "[--nand-ids file [--nand-ordinary]] "
              "[--i2c0-sensors [--compass-trim X Y Z] [--pmu-reg0 N|pending [--pmu-setup "
              "[--pmu-saved [--pmu-gp REG BYTE]... [--pmu-saved-name N]] [--pmu-report N] [--pmu-control N] [--pmu-reg-0x26 N] [--pmu-rail REG BYTE]... [--pmu-status N [--pmu-pins LO HI]]]]] [--nor-empty-banks [--nor-erased-pair]] "
              "[--iboot-dsim [--dsim-readback FILE [--pinot-id FILE]]] "
              "kernel.macho devicetree.bin\n"
              "Only iPhone2,1 10B500 is supported. Steps and optional 16-bit test seed are decimal.\n",
              stderr);
        return 2;
    }
    uint8_t *kernel = read_image(argv[argc - 2], KERNEL_SIZE, kernel_hash);
    if (!kernel) {
        fputs("Expected the complete iPhone2,1 10B500 kernel Mach-O.\n", stderr);
        return 2;
    }
    uint8_t *tree = read_image(argv[argc - 1], TREE_SIZE, tree_hash);
    if (!tree) {
        fputs("Expected the original iPhone2,1 10B500 device tree.\n", stderr);
        free(kernel);
        return 2;
    }
    uint8_t *iboot = NULL;
    n88_gpio_t gpio;
    if (paths.iboot) {
        /* The product getter at 0x4ff1b520 in this build returns a pointer
         * to 20 immutable bytes at 0x4ff2a834. No board serial is involved. */
        iboot = read_image(paths.iboot, N88_IBOOT_SIZE, iboot_hash);
        if (!iboot) {
            fputs("Expected the original iPhone2,1 10B500 iBoot payload.\n", stderr);
            free(tree);
            free(kernel);
            return 2;
        }
        memcpy(options.product_id, iboot + PRODUCT_ID_OFFSET, N88_PRODUCT_ID_SIZE);
        options.has_product_id = true;
        if (paths.gpio_levels) {
            /* Same early table as 10B500 LLB offset 0x112b0. */
            memcpy(gpio.controls, iboot + GPIO_TABLE_OFFSET, sizeof gpio.controls);
            uint8_t *levels = read_exact(paths.gpio_levels, sizeof gpio.levels);
            if (!levels) {
                fputs("Expected one byte per N88 GPIO pin.\n", stderr);
                free(iboot);
                free(tree);
                free(kernel);
                return 2;
            }
            memcpy(gpio.levels, levels, sizeof gpio.levels);
            free(levels);
            options.gpio = &gpio;
        }
        if (paths.dsim) options.display_iboot = iboot;
    }
    uint8_t *llb = NULL;
    if (paths.llb) {
        llb = read_image(paths.llb, N88_LLB_SIZE, llb_hash);
        if (!llb) {
            fputs("Expected the original iPhone2,1 10B500 LLB payload.\n", stderr);
            free(iboot);
            free(tree);
            free(kernel);
            return 2;
        }
        options.llb = llb;
    }
    n88_dart_inputs_t dart;
    if (paths.dart) {
        uint8_t *bytes = read_exact(paths.dart, sizeof dart.bank);
        if (!bytes) {
            fputs("Expected N88 DART inputs for both banks.\n", stderr);
            free(llb);
            free(iboot);
            free(tree);
            free(kernel);
            return 2;
        }
        memcpy(dart.bank, bytes, sizeof dart.bank);
        free(bytes);
        options.dart = &dart;
    }
    n88_dsim_inputs_t readback;
    if (paths.readback) {
        uint8_t *bytes = read_exact(paths.readback, sizeof readback.bytes);
        if (!bytes) {
            fputs("Expected N88 DSIM readback inputs.\n", stderr);
            free(llb);
            free(iboot);
            free(tree);
            free(kernel);
            return 2;
        }
        memcpy(readback.bytes, bytes, sizeof readback.bytes);
        free(bytes);
        options.readback = &readback;
    }
    n88_nand_inputs_t nand;
    if (paths.nand) {
        uint8_t *bytes = read_exact(paths.nand, sizeof nand.id);
        if (!bytes) {
            fputs("Expected 144 N88 NAND ID sample bytes.\n", stderr);
            free(llb);
            free(iboot);
            free(tree);
            free(kernel);
            return 2;
        }
        memcpy(nand.id, bytes, sizeof nand.id);
        free(bytes);
        options.nand = &nand;
        options.nand_iboot = iboot;
    }
    uint8_t *panel = NULL;
    if (paths.panel) {
        panel = read_exact(paths.panel, PINOT_PANEL_ID_BYTES);
        if (!panel) {
            fputs("Expected 15 Pinot panel identity bytes.\n", stderr);
            free(llb);
            free(iboot);
            free(tree);
            free(kernel);
            return 2;
        }
        options.panel_identity = panel;
    }
    static n88_handoff_t guest;
    bool ready = n88_handoff_init(&guest, tree, TREE_SIZE, &options) &&
                 (!paths.spi0 || n88_spi0_attach(&guest)) &&
                 (!paths.swi || n88_swi_attach(&guest)) &&
                 (!paths.fmi || n88_fmi_attach(&guest, paths.ecc)) &&
                 (!paths.sdhc || n88_sdhc_attach(&guest, paths.sdhc)) &&
                 (!paths.iop || n88_iop_attach(&guest)) &&
                 load_kernel(&guest, kernel);
    free(panel);
    free(llb);
    free(iboot);
    free(tree);
    free(kernel);
    if (!ready) {
        fputs("N88 handoff preparation failed.\n", stderr);
        n88_handoff_free(&guest);
        return 2;
    }
    printf("iPhone2,1 N88AP iOS 6.1.6 10B500 verified inputs, prepared kernel entry\n"
           "Generic A8 r3p2 L1I/D=32/32 KiB L2=256 KiB without ECC, 25 cycles/tick, %s\n",
           options.has_seed ? "explicit test seed" : "no seed supplied");
    if (options.empty_config)
        puts("No SrNm or SwBh factory records, fresh empty NVRAM variables");
    if (options.has_die)
        puts("Virtual die words supplied, N88 chip-id and unique-chip-id published");
    if (options.swi_vcores)
        puts("N88 PMU swi-vcores published from virtual CHIPID");
    if (options.chip_b5)
        puts("Selected N88 chip revision B5 (0x15)");
    if (options.zero_backlight)
        puts("Selected zero display backlight calibration");
    if (options.has_product_id)
        puts("Product ID from verified N88 iBoot payload");
    if (options.gpio)
        puts("Early N88 GPIO controls with explicit DATA observations");
    if (paths.llb)
        printf("LLB setup %u instructions, mode 0 and refresh %u instructions, "
               "%u PLL reads, 24 MHz, 32 reference cycles to settle, zero initial gates\n",
               guest.clocks.steps, guest.clocks.mode_steps, guest.clocks.pll_reads);
    if (options.dart)
        printf("External DART observations, table input masks %04x/%04x\n",
               (unsigned)guest.board.dart[0].table_input_mask,
               (unsigned)guest.board.dart[1].table_input_mask);
    if (paths.spi0)
        printf("SPI0 cold SST25VF080B candidate %s, 24 MHz NCLK, GPIO 148, gate 9\n",
               options.nor_erased ? "with fresh NVRAM and erased sectors fa/fb" :
               options.nor_empty_banks ? "with two fresh NVRAM banks only" : "without array");
    if (options.sensors)
        printf("I2C0 auxiliary byte zero, 400 kHz, LIS331DL 1d, AK8973 1e %s, 1f absent\n",
               options.has_trim ? "with virtual trim" : "without EEPROM");
    if (paths.dsim)
        printf("iBoot DSIM body %u instructions, %u delays, %u controller writes, "
               "explicit idle state and 24 MHz clocks\n",
               guest.display.steps, guest.display.delays, guest.display.writes);
    if (paths.readback) {
        const s5l8920_dsim_readback_input_t *r = &guest.display.controller.readback_initial;
        printf("DSIM passive inputs %08" PRIx32 ", PLL timer view %u\n", r->known, (unsigned)r->timer);
    }
    if (paths.panel)
        printf("Powered Pinot test panel, GPIO 40, %u setup instructions, "
               "%u packets, %u reply, LCD properties from iBoot\n",
               guest.display.panel_steps, guest.display.packets, guest.display.replies);
    if (paths.swi)
        puts("SWI powered idle 0/0, 24 MHz source, 77 divided cycles, no receiver");
    if (options.audio_routes)
        printf("LLB AudioComplex setup %u instructions, inferred three-channel request, "
               "I2S sources 1/3/5, no active streams\n", guest.audio_steps);
    if (options.no_device_keys)
        puts("All hardware key slots unavailable, explicit disable mask ffff");
    if (paths.iop)
        printf("ARMv4T IOP, one instruction per tick while running, %u cache lines, "
               "256 MiB window excluding handoff, VIC and timer\n", N88_IOP_CACHE_LINES);
    if (paths.nand) {
        const n88_nand_report_t *r = &guest.nand;
        printf("iBoot NAND discovery %u steps, %u IRQs, resets %u/%u, IDs %u/%u, "
               "%" PRIu32 " chips, bitmap %04" PRIx32 ", 25 property words, no pages\n",
               r->steps, r->irqs, r->resets[0], r->resets[1], r->reads[0], r->reads[1],
               r->value[2], r->value[3]);
    }
    if (options.nand_ordinary)
        puts("Non-toggle, non-PPN disk, retaining 15 unchanged layout words");
    if (paths.fmi) puts("Two cold FMI controllers without page media");
    if (paths.ecc) puts("Empty FMI ECC queues, unknown pending bits, no result or event source");
    if (paths.sdhc)
        printf("Cold SDHC, functional reset clock=%u internal source=%u, no card model\n",
               (unsigned)(paths.sdhc != N88_SDHC_STOPPED), (unsigned)(paths.sdhc == N88_SDHC_CLOCKED));
    if (options.pmu0.mode == N88_PMU0_PENDING)
        puts("PMU 74/00 first byte read held pending");
    if (options.pmu0.mode == N88_PMU0_SAMPLE)
        printf("PMU 74/00 single external sample %02x\n", (unsigned)options.pmu0.sample);
    guest.wait_page = paths.wait_page;
    if (guest.wait_page) puts("Unbacked page requests held pending");
    int result = run(&guest, steps);
    if (options.pmu0.mode)
        printf("PMU 74/00 sequence=%" PRIu64 " delivered=%u\n", guest.pmu0_sequence,
               (unsigned)(guest.pmu0_sequence && options.pmu0.mode == N88_PMU0_SAMPLE));
    if (options.pmu_saved) {
        const s5l8920_pmu_saved_t *s = &guest.board.pmu_saved;
        printf("PMU saved initial=%02x written=%02x bytes=",
               (unsigned)s->configured, (unsigned)s->programmed);
        for (unsigned i = 0; i < S5L8920_PMU_SAVED_COUNT; ++i) {
            if ((s->configured | s->programmed) & (1u << i)) printf("%02x", (unsigned)s->value[i]);
            else fputs("--", stdout);
        }
        putchar('\n');
    }
    if (options.pmu_inputs.has_saved_name || guest.pmu_name_written)
        printf("PMU 74/68 written=%u bytes=%02x%02x%02x%02x\n",
               (unsigned)guest.pmu_name_written, (unsigned)guest.pmu_name[0],
               (unsigned)guest.pmu_name[1], (unsigned)guest.pmu_name[2],
               (unsigned)guest.pmu_name[3]);
    if (options.pmu_inputs.has_report)
        printf("PMU 74/0e sample=%02x sequence=%" PRIu64 "\n",
               (unsigned)guest.pmu_inputs.report, guest.pmu_report_sequence);
    if (options.pmu_inputs.has_control)
        printf("PMU control initial=%02x value=%02x\n",
               (unsigned)guest.board.pmu_control_initial, (unsigned)guest.board.pmu_control_value);
    if (options.pmu_inputs.has_reg26)
        printf("PMU 74/26 initial=%02x value=%02x\n",
               (unsigned)guest.pmu_inputs.reg26, (unsigned)guest.pmu_reg26);
    if (options.pmu_inputs.rail_count) {
        const s5l8920_pmu_voltage_t *v = &guest.board.pmu_voltage;
        printf("PMU voltage configured=%02x programmed=%02x slots=", (unsigned)v->configured,
               (unsigned)v->programmed);
        for (unsigned j = 0; j < S5L8920_PMU_VOLTAGE_REGISTERS; ++j) {
            if (v->configured & (1u << j)) printf("%02x", (unsigned)v->value[j]);
            else printf("--");
        }
        putchar('\n');
    }
    if (options.pmu_inputs.has_status)
        printf("PMU external status=%08" PRIx32 "\n", options.pmu_inputs.status);
    if (options.pmu_inputs.has_pins) {
        const s5l8920_pmu_config_t *cfg = &guest.board.pmu_config;
        printf("PMU external pins=");
        for (unsigned j = 0; j < 8; ++j) printf("%02x", (unsigned)options.pmu_inputs.pins[j]);
        printf(" written=%02x", (unsigned)cfg->pins_programmed);
        if (cfg->pins_programmed == 0xff) {
            printf(" data=");
            for (unsigned j = 0; j < 8; ++j) printf("%02x", (unsigned)cfg->pins[j]);
        }
        putchar('\n');
    }
    if (options.pmu_setup) {
        const s5l8920_pmu_events_t *e = &guest.board.pmu_events;
        const s5l8920_pmu_config_t *cfg = &guest.board.pmu_config;
        printf("PMU mask-valid=%x masks=%08" PRIx32 " suspend=%u",
               (unsigned)e->masks_programmed, e->masks, (unsigned)cfg->suspend_programmed);
        if (cfg->suspend_programmed)
            printf(" data=%02x%02x", (unsigned)cfg->suspend[0], (unsigned)cfg->suspend[1]);
        printf(" events-known=%u status-known=%u\n", (unsigned)e->configured, (unsigned)e->status_valid);
    }
    if (paths.sdhc)
        printf("SDHC gate=%08" PRIx32 " reset=%02x completions=%" PRIu64
               " clock=%04x stable=%u starts=%" PRIu64 "\n",
               guest.board.clock_gate[S5L8920_SDHC_GATE].value, (unsigned)guest.sdhc.reset_pending,
               guest.sdhc_resets, (unsigned)guest.sdhc.clock_control, (unsigned)guest.sdhc.clock_stable,
               guest.sdhc_starts);
    if (paths.fmi) {
        for (unsigned i = 0; i < S5L8920_FMI_COUNT; ++i) {
            const s5l8920_fmi_t *f = &guest.fmi[i];
            printf("FMI%u enabled=%u held=%u programmed=%04x selected=%02x "
                   "pending=%u commands=%" PRIu64 " sector=%u\n",
                   i, (unsigned)f->enabled, (unsigned)f->reset_asserted,
                   (unsigned)f->programmed, (unsigned)f->selected, (unsigned)f->pending,
                   f->commands, (unsigned)f->sector_pending);
            if (paths.wait_page)
                printf("FMI%u first page tick=%" PRIu64 " fstatus=%08" PRIx32 "\n",
                       i, guest.page_wait_since[i], f->status);
            if (paths.ecc) {
                printf("FMI%u ECC cleared=%u results=%zu known=%02" PRIx32
                       " events=%02" PRIx32 " sector-config=%08" PRIx32 " control=%08" PRIx32 "\n",
                       i, (unsigned)f->ecc_clear_seen, f->ecc_count, f->ecc_pending_known,
                       f->ecc_pending, f->sector_configuration, f->ecc_control);
                if (f->pending)
                    printf("FMI%u command=%08" PRIx32 " address=%08" PRIx32 " high=%08" PRIx32
                           " end=%08" PRIx32 " bytes=%" PRIu64 " stream=%" PRIu64 "\n",
                           i, f->command, f->address, f->address_high, f->address_end,
                           f->bytes_latched, f->stream_bytes);
            }
        }
    }
    if (paths.iop) {
        const s5l8920_iop_t *iop = &guest.iop->core;
        const s5l8920_iop_failure_t *f = &iop->failure;
        printf("IOP reset=%u held=%u run=%u retired=%" PRIu64 " ip=%08" PRIx32
               " outcome=%u written=%" PRIu64 " base=%08" PRIx32 " length=%" PRIu32 "\n",
               (unsigned)iop->reset_seen, (unsigned)iop->reset_asserted, (unsigned)iop->running,
               iop->cpu.cycles, iop->cpu.r[15], (unsigned)guest.iop->status, iop->bytes_written,
               iop->firmware_base, iop->firmware_size);
        if (f->reason)
            printf("IOP failure=%u %s address=%08" PRIx32 " width=%u at=%08" PRIx32
                   " data=%08" PRIx32 "\n", (unsigned)f->reason, f->write ? "write" : "read",
                   f->address, f->size, f->pc, f->value);
    }
    if (options.audio_routes)
        printf("AudioComplex request=%02x slots=%02x gate=%08" PRIx32 "\n",
               (unsigned)guest.board.audio_routing.requested,
               (unsigned)guest.board.audio_routing.programmed,
               guest.board.clock_gate[S5L8920_AUDIO_GATE].value);
    if (paths.swi)
        printf("SWI programmed=%02x control=%08" PRIx32 " delay=%08" PRIx32
               " sequence=%" PRIu64 " pending=%u remaining=%" PRIu32 "\n",
               (unsigned)guest.swi.known, guest.swi.control, guest.swi.str_delay,
               guest.swi.sequence, (unsigned)guest.swi.pending, guest.swi.remaining);
    if (options.has_trim)
        printf("Compass trim=%02x/%02x/%02x gain=%02x/%02x/%02x mode=%02x\n",
               (unsigned)options.trim[0], (unsigned)options.trim[1], (unsigned)options.trim[2],
               (unsigned)guest.compass.gain[0], (unsigned)guest.compass.gain[1],
               (unsigned)guest.compass.gain[2], (unsigned)guest.compass.ms1);
    if (options.sensors) {
        const s5l8920_i2c_t *bus = &guest.board.i2c[0];
        printf("I2C0 accel=%" PRIu64 " compass=%" PRIu64 " nacks=%" PRIu64 "\n",
               guest.accel_transfers, guest.compass_transfers, guest.address_nacks);
        if (bus->active)
            printf("I2C0 pending=%" PRIu64 " addr=%02x reg=%02x %s length=%u remaining=%" PRIu64 "\n",
                   bus->sequence, (unsigned)bus->address, (unsigned)bus->subaddress,
                   bus->write ? "write" : "read", (unsigned)bus->length, guest.i2c0_remaining);
    }
    if (paths.spi0)
        printf("SPI0 bytes=%" PRIu64 " flash-sr=%02x selected=%u command=%02x address=%06" PRIx32 "\n",
               guest.spi0_bytes, (unsigned)guest.spi0_flash.status,
               (unsigned)guest.spi0_flash.selected, (unsigned)guest.spi0_flash.command,
               guest.spi0_flash.address);
    if (options.dart) {
        for (unsigned i = 0; i < S5L8920_DART_COUNT; ++i)
            printf("DART%u segments=%04x config=%08" PRIx32 "\n", i,
                   (unsigned)guest.board.dart[i].programmed, guest.board.dart[i].config);
    }
    n88_handoff_free(&guest);
    return result;
}
