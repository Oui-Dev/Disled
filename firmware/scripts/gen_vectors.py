# SPDX-License-Identifier: GPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 The Disled contributors
# Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
"""Turn protocol/vectors/v3.json into the rows of two C tables.

Runs before the native build; test_protocol.c holds the type of a row. The
structs of protocol.h name their fields as the JSON does, and the C constants
carry the names of its values in capitals, so nothing here lists the fields of
a message. Vectors with a "decode_error" are messages that hosts refuse, such
as those of an older lamp: they are left out.
"""

import json
from pathlib import Path

Import("env")  # noqa: F821 - provided by PlatformIO

PREFIXES = {"link": "USB_LINK", "source": "CHANGE_SOURCE", "reason": "PROTO_ALERT",
            "press": "PROTO_PRESS", "error": "PROTO_ERR"}
# The JSON names each bit of these bytes, set when its key holds a value.
FLAGS = {
    "info": ("flags", {"debug_build": "PROTO_INFO_FLAG_DEBUG_BUILD",
                       "fault": "PROTO_INFO_FLAG_FAULT"}),
    "diagnostics": ("flags", {"light_sensor_present": "PROTO_DIAG_FLAG_LIGHT_SENSOR",
                              "crystal_running": "PROTO_DIAG_FLAG_CRYSTAL"}),
    "self_test_result": ("results", {"light_sensor_ok": "SELF_TEST_LIGHT_OK",
                                     "touch_idle_ok": "SELF_TEST_TOUCH_IDLE_OK",
                                     "touch_pressed": "SELF_TEST_TOUCH_PRESSED",
                                     "completed": "SELF_TEST_COMPLETED"}),
}


def c_list(items):
    return "{ %s }" % ", ".join(items)


def c_struct(fields):
    """An initializer from the C text of each field."""
    return c_list(".%s = %s" % field for field in fields.items())


def c_value(key, value):
    if isinstance(value, dict):
        return c_struct({name: c_value(name, item) for name, item in value.items()})
    if isinstance(value, list):
        return c_list(c_value(key, item) for item in value)
    if isinstance(value, int):  # a boolean too, 0 or 1
        return "%d%s" % (value, "" if value < 0 else "u")
    if key == "uid":
        return c_list("0x%02x" % byte for byte in bytes.fromhex(value))
    if key == "firmware_version":
        return json.dumps(value)
    return "%s_%s" % (PREFIXES.get(key, key.upper()), value.upper())


def c_body(kind, values):
    fields = {key: c_value(key, value) for key, value in values.items() if value is not None}
    if kind == "set_state":
        fields["fields"] = " | ".join("LAMP_FIELD_" + ("POWER" if key == "on" else key.upper())
                                      for key in values)
    if kind in FLAGS:
        byte, names = FLAGS[kind]
        fields = {key: text for key, text in fields.items() if not isinstance(values[key], bool)}
        fields[byte] = " | ".join(name for key, name in names.items() if values[key]) or "0"
    if "slots" in values:
        fields["count"] = str(len(values["slots"]))
    return c_struct(fields)


def c_report(vector):
    """The report that a command or a message is, from its values."""
    message = "message" in vector
    values = dict(vector["message"] if message else vector["command"])
    kind = values.pop("kind")
    if "capabilities" in vector:
        values["capabilities"] = vector["capabilities"]
    fields = [".type = PROTO_%s_%s" % ("MSG" if message else "CMD", kind.upper()),
              ".seq = %d" % vector["seq"]]
    if values:
        fields += [".length = sizeof(((proto_report_t *)0)->body.%s)" % kind,
                   ".body = { .%s = %s }" % (kind, c_body(kind, values))]
    return c_list(fields)


def row(vector):
    status = vector.get("status", "ok")
    fields = [".name = \"%s\"" % vector["name"],
              ".status = " + ("PROTO_OK" if status == "ok" else "PROTO_ERR_" + status.upper()),
              ".bytes = " + c_list("0x" + pair for pair in vector["bytes"].split())]
    if status == "ok" and vector.get("canonical", True):
        fields += [".canonical = true", ".report = " + c_report(vector)]
    return "    %s,\n" % c_list(fields)


def generate(source, target):
    doc = json.loads(source.read_text(encoding="utf-8"))
    text = "/* Generated from protocol/vectors/v3.json by scripts/gen_vectors.py. Do not edit. */\n"
    text += "static const uint8_t vectors_version[] = %s;\n" % c_value("", doc["protocol_version"])
    for table in ("commands", "messages"):
        rows = [row(vector) for vector in doc[table] if "decode_error" not in vector]
        text += "static const vector_t %s[] = {\n%s};\n" % (table, "".join(rows))
    # Every test suite runs this script, and on Windows rewriting the header
    # can fail while another process still holds it open.
    if not target.exists() or target.read_text(encoding="utf-8") != text:
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8", newline="\n")


generated = Path(env.subst("$BUILD_DIR")) / "generated"  # noqa: F821
generate(Path(env.subst("$PROJECT_DIR")).parent / "protocol/vectors/v3.json",  # noqa: F821
         generated / "protocol_vectors.h")
env.Append(CPPPATH=[str(generated)])  # noqa: F821
