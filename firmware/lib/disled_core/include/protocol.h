/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * The reports of the USB HID protocol v3.0 (protocol/README.md): the packed
 * structs are the bytes of the wire, little-endian as this chip is.
 */
#ifndef DISLED_PROTOCOL_H
#define DISLED_PROTOCOL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "disled_types.h"
#include "lamp_fsm.h"
#include "touch_cycle.h"

#define PROTO_VERSION_MAJOR 3u
#define PROTO_VERSION_MINOR 0u

/* HID report IDs: commands go from the host to the device, messages from
 * the device to the host. */
#define PROTO_REPORT_ID_COMMAND 1u
#define PROTO_REPORT_ID_MESSAGE 2u

/* Payload bytes of one report, after the report ID. */
#define PROTO_REPORT_SIZE   63u
#define PROTO_HEADER_SIZE   3u /* type, seq, length */
#define PROTO_MAX_BODY_SIZE (PROTO_REPORT_SIZE - PROTO_HEADER_SIZE)

/* 0x09 and 0x0F, and capability bits 5 and 10, are reserved (protocol/README.md). */

/* From the host to the device. */
#define PROTO_CMD_GET_INFO              0x01u
#define PROTO_CMD_GET_STATE             0x02u
#define PROTO_CMD_SET_STATE             0x03u
#define PROTO_CMD_SET_TELEMETRY         0x04u
#define PROTO_CMD_RESET                 0x05u
#define PROTO_CMD_SET_AUTO_BIAS         0x06u
#define PROTO_CMD_GET_DIAGNOSTICS       0x07u
#define PROTO_CMD_SELF_TEST             0x08u
#define PROTO_CMD_SET_COLOR             0x0Au
#define PROTO_CMD_GET_COLOR             0x0Bu
#define PROTO_CMD_SET_TOUCH_CYCLE       0x0Cu
#define PROTO_CMD_GET_TOUCH_CYCLE       0x0Du
#define PROTO_CMD_ALERT                 0x0Eu
#define PROTO_CMD_SET_TOUCH_SENSITIVITY 0x10u
#define PROTO_CMD_GET_GAMUT             0x11u

/* From the device to the host. */
#define PROTO_MSG_INFO             0x81u
#define PROTO_MSG_STATE            0x82u
#define PROTO_MSG_TELEMETRY        0x83u
#define PROTO_MSG_DIAGNOSTICS      0x84u
#define PROTO_MSG_SELF_TEST_RESULT 0x85u
#define PROTO_MSG_COLOR            0x86u
#define PROTO_MSG_TOUCH_CYCLE      0x87u
#define PROTO_MSG_ALERT_DONE       0x88u
#define PROTO_MSG_TOUCH            0x89u
#define PROTO_MSG_GAMUT            0x8Au
#define PROTO_MSG_ACK              0x8Eu
#define PROTO_MSG_ERROR            0x8Fu

/* INFO capabilities. */
#define PROTO_CAP_TELEMETRY         (1u << 0)
#define PROTO_CAP_DEBUG_CONSOLE     (1u << 1)
#define PROTO_CAP_AUTO_BIAS         (1u << 2)
#define PROTO_CAP_DIAGNOSTICS       (1u << 3)
#define PROTO_CAP_SELF_TEST         (1u << 4)
#define PROTO_CAP_CUSTOM_COLORS     (1u << 6)
#define PROTO_CAP_TOUCH_CYCLE       (1u << 7)
#define PROTO_CAP_TOUCH_MODE        (1u << 8)
#define PROTO_CAP_ALERT             (1u << 9)
#define PROTO_CAP_TOUCH_SENSITIVITY (1u << 11)
#define PROTO_CAP_PRESSES           (1u << 12) /* TOUCH at every short press */

/* ALERT_DONE reasons. */
#define PROTO_ALERT_COMPLETED 0u /* every breath shown */
#define PROTO_ALERT_LAMP_OFF  1u /* the lamp was turned off */
#define PROTO_ALERT_SUSPENDED 2u /* USB suspend */
#define PROTO_ALERT_CANCELLED 3u /* ALERT with a count of 0 */
#define PROTO_ALERT_SELF_TEST 4u /* SELF_TEST took the LED */

/* TOUCH presses. */
#define PROTO_PRESS_SHORT 0u

/* INFO flags. */
#define PROTO_INFO_FLAG_DEBUG_BUILD (1u << 0)
#define PROTO_INFO_FLAG_FAULT       (1u << 1)

/* DIAGNOSTICS flags. */
#define PROTO_DIAG_FLAG_LIGHT_SENSOR (1u << 0)
#define PROTO_DIAG_FLAG_CRYSTAL      (1u << 1)

/* Shortest telemetry period, in ms (0 stops the stream). */
#define PROTO_TELEMETRY_MIN_MS 20u

typedef enum {
    PROTO_OK = 0,
    PROTO_ERR_UNKNOWN_COMMAND = 1,
    PROTO_ERR_BAD_LENGTH = 2,
    PROTO_ERR_BAD_VALUE = 3,
    PROTO_ERR_BUSY = 4,
    PROTO_ERR_LAMP_OFF = 5, /* no alert while the lamp is off */
} proto_status_t;

#define PROTO_PACKED __attribute__((packed))
_Static_assert(__BYTE_ORDER__ == __ORDER_LITTLE_ENDIAN__, "the structs are the bytes of the wire");

typedef struct PROTO_PACKED {
    uint8_t protocol[2]; /* major, minor: first in every version */
    uint8_t firmware[3]; /* major, minor, patch */
    uint8_t board_revision;
    uint8_t uid[12];
    uint32_t capabilities; /* PROTO_CAP_* */
    uint8_t reset_cause;   /* reset_cause_t */
    uint8_t flags;         /* PROTO_INFO_FLAG_* */
    struct PROTO_PACKED {
        uint32_t mcause;
        uint32_t mepc;
    } fault; /* zeros without a fault */
    char firmware_version[24] __attribute__((nonstring));
} proto_info_t;

typedef struct PROTO_PACKED {
    uint16_t state_seq;
    uint8_t on;
    uint8_t color;           /* palette slot */
    uint8_t brightness_mode; /* brightness_mode_t */
    uint8_t manual_level;    /* percent */
    uint8_t applied_level;   /* percent */
    uint8_t link;            /* usb_link_t */
    uint8_t source;          /* change_source_t */
    uint8_t touch_mode;      /* touch_mode_t */
    /* The chromaticity of the slot: as the host set it, or that of a
     * built-in color. */
    xy16_t xy;
} proto_state_t;

typedef struct PROTO_PACKED {
    uint32_t uptime_ms;
    uint16_t touch_raw;
    uint16_t touch_value;
    uint16_t touch_baseline;
    int16_t touch_delta_permille;
    uint8_t touch_state; /* touch_state_t */
    uint32_t lux_centi;
    uint16_t als_raw;
    uint16_t duty[LED_CHANNEL_COUNT]; /* whole timer ticks */
    uint16_t led_current_ma_x10;
    uint16_t cap_ma;
    uint8_t link; /* usb_link_t */
    uint16_t level_permille;
} proto_telemetry_t;

typedef struct PROTO_PACKED {
    uint32_t uptime_ms;
    uint16_t boots;           /* since power-up */
    uint16_t watchdog_resets; /* since power-up */
    uint16_t faults;          /* since power-up */
    struct PROTO_PACKED {
        uint32_t mcause;
        uint32_t mepc;
        uint32_t mtval;
    } last_fault;            /* since power-up, zeros without a fault */
    uint16_t stack_free_min; /* bytes, since boot */
    uint16_t i2c_errors;
    uint16_t light_sensor_probes;
    uint16_t touch_samples_lost;
    uint16_t touch_recalibrations;
    uint16_t usb_suspends;
    int8_t auto_bias;         /* percent */
    uint8_t flags;            /* PROTO_DIAG_FLAG_* */
    int8_t touch_sensitivity; /* percent */
} proto_diagnostics_t;

typedef struct PROTO_PACKED {
    uint8_t results; /* SELF_TEST_* bits (self_test.h) */
    uint32_t lux_centi;
    uint16_t touch_baseline;
    int16_t touch_peak_permille;
} proto_self_test_result_t;

typedef struct PROTO_PACKED {
    uint8_t slot;
    xy16_t xy; /* a chromaticity, or 0, 0 for an empty slot */
} proto_color_t;

typedef struct PROTO_PACKED {
    xy16_t red;
    xy16_t green;
    xy16_t blue;
} proto_gamut_t;

typedef struct PROTO_PACKED {
    uint8_t count; /* breaths; 0 stops a running alert */
    uint16_t period_ms;
} proto_alert_t;

typedef union PROTO_PACKED {
    /* From the host to the device. */
    lamp_request_t set_state;
    struct PROTO_PACKED {
        uint16_t period_ms; /* 0 stops the stream */
    } set_telemetry;
    struct {
        int8_t bias; /* percent */
    } set_auto_bias;
    proto_color_t set_color;
    struct {
        uint8_t slot;
    } get_color;
    touch_cycle_t set_touch_cycle; /* a host may end it after its last slot */
    proto_alert_t alert;
    struct {
        int8_t percent;
    } set_touch_sensitivity;

    /* From the device to the host. */
    proto_info_t info;
    proto_state_t state;
    proto_telemetry_t telemetry;
    proto_diagnostics_t diagnostics;
    proto_self_test_result_t self_test_result;
    proto_color_t color;
    touch_cycle_t touch_cycle;
    struct {
        uint8_t reason; /* PROTO_ALERT_* */
    } alert_done;
    struct {
        uint8_t press; /* PROTO_PRESS_* */
    } touch;
    proto_gamut_t gamut;
    struct {
        uint8_t command;
    } ack;
    struct {
        uint8_t command;
        uint8_t error; /* proto_status_t */
    } error;

    uint8_t bytes[PROTO_MAX_BODY_SIZE]; /* the room of a report */
} proto_body_t;

typedef struct PROTO_PACKED {
    uint8_t type; /* PROTO_CMD_* or PROTO_MSG_* */
    uint8_t seq;
    uint8_t length; /* of the body; zeros follow it */
    proto_body_t body;
} proto_report_t;

_Static_assert(sizeof(proto_report_t) == PROTO_REPORT_SIZE, "every body fits one report");
_Static_assert(sizeof(proto_info_t) == 56u, "INFO body");
_Static_assert(sizeof(proto_state_t) == 14u, "STATE body");
_Static_assert(sizeof(proto_telemetry_t) == 32u, "TELEMETRY body");
_Static_assert(sizeof(proto_diagnostics_t) == 37u, "DIAGNOSTICS body");
_Static_assert(sizeof(proto_self_test_result_t) == 9u, "SELF_TEST_RESULT body");
_Static_assert(sizeof(proto_color_t) == 5u, "SET_COLOR and COLOR bodies");
_Static_assert(sizeof(proto_gamut_t) == 12u, "GAMUT body");
_Static_assert(sizeof(proto_alert_t) == 3u, "ALERT body");
_Static_assert(sizeof(lamp_request_t) == 6u, "SET_STATE body");
_Static_assert(sizeof(touch_cycle_t) == 10u, "SET_TOUCH_CYCLE and TOUCH_CYCLE bodies");

/* PROTO_OK for a known command with a valid body, the error to answer
 * otherwise. Extra body bytes are ignored, so that newer hosts can extend a
 * command. The application checks that the slots hold a color. */
proto_status_t proto_check_command(const proto_report_t *command);

#endif /* DISLED_PROTOCOL_H */
