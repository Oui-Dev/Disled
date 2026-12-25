/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * The structs of protocol.h against the bytes of the shared vectors.
 */
#include <string.h>
#include <unity.h>

#include "protocol.h"
#include "self_test.h"
#include "touch_detector.h"

typedef struct {
    const char *name;
    proto_status_t status; /* of a command */
    uint8_t bytes[PROTO_REPORT_SIZE];
    bool canonical;        /* `bytes` are exactly what `report` makes */
    proto_report_t report; /* from the values that the JSON names */
} vector_t;

/* protocol/vectors/v3.json, turned into C by scripts/gen_vectors.py. */
#include "protocol_vectors.h"

static proto_status_t check(const uint8_t bytes[PROTO_REPORT_SIZE])
{
    proto_report_t command;
    memcpy(&command, bytes, sizeof command);
    return proto_check_command(&command);
}

static void test_vectors_match_the_protocol_version(void)
{
    TEST_ASSERT_EQUAL_UINT8(PROTO_VERSION_MAJOR, vectors_version[0]);
    TEST_ASSERT_EQUAL_UINT8(PROTO_VERSION_MINOR, vectors_version[1]);
}

static void test_command_vectors(void)
{
    for (size_t i = 0; i < sizeof commands / sizeof commands[0]; i++) {
        const vector_t *v = &commands[i];
        TEST_ASSERT_EQUAL_MESSAGE(v->status, check(v->bytes), v->name);
        if (v->canonical) {
            proto_report_t report = v->report;
            if (report.type == PROTO_CMD_SET_TOUCH_CYCLE) {
                /* A host sends the slots in use alone. */
                report.length = (uint8_t)(1u + report.body.set_touch_cycle.count);
            }
            TEST_ASSERT_EQUAL_HEX8_ARRAY_MESSAGE(v->bytes, &report, PROTO_REPORT_SIZE, v->name);
        }
    }
}

static void test_message_vectors(void)
{
    for (size_t i = 0; i < sizeof messages / sizeof messages[0]; i++) {
        const vector_t *v = &messages[i];
        if (v->canonical) {
            TEST_ASSERT_EQUAL_HEX8_ARRAY_MESSAGE(v->bytes, &v->report, PROTO_REPORT_SIZE, v->name);
        }
    }
}

static void test_the_limits_that_the_vectors_leave_out(void)
{
    static const struct {
        const char *name;
        proto_status_t status;
        uint8_t bytes[PROTO_REPORT_SIZE];
    } cases[] = {
        { "the longest body", PROTO_OK, { PROTO_CMD_GET_STATE, 1, 60 } },
        { "an oversized one", PROTO_ERR_BAD_LENGTH, { PROTO_CMD_GET_STATE, 1, 61 } },
        { "no bias", PROTO_ERR_BAD_LENGTH, { PROTO_CMD_SET_AUTO_BIAS, 1, 0, 10 } },
        { "bias 50", PROTO_OK, { PROTO_CMD_SET_AUTO_BIAS, 1, 1, 50 } },
        { "bias -51", PROTO_ERR_BAD_VALUE, { PROTO_CMD_SET_AUTO_BIAS, 1, 1, 0xCD } },
        { "no telemetry", PROTO_OK, { PROTO_CMD_SET_TELEMETRY, 1, 2, 0 } },
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        TEST_ASSERT_EQUAL_MESSAGE(cases[i].status, check(cases[i].bytes), cases[i].name);
    }
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_vectors_match_the_protocol_version);
    RUN_TEST(test_command_vectors);
    RUN_TEST(test_message_vectors);
    RUN_TEST(test_the_limits_that_the_vectors_leave_out);
    return UNITY_END();
}
