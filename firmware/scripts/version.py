# SPDX-License-Identifier: GPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 The Disled contributors
# Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
"""Inject the firmware version into the build.

version.txt, which release-please writes, holds the version. A build of its
tag, ``fw-vX.Y.Z``, reports exactly ``X.Y.Z``. Any other one adds what git
says of its sources: the commits since the tag, the short hash, ``-dirty``.
"""

import subprocess
from pathlib import Path

Import("env")  # noqa: F821 - provided by PlatformIO


def git_describe(project, tag):
    """The sources as git names them, from `tag` if it can; None without git."""
    try:
        # --tags: the tags of release-please are lightweight.
        return subprocess.run(
            ["git", "describe", "--tags", "--match", tag, "--always", "--dirty"],
            cwd=project,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return None


def version_text(project, version):
    tag = "fw-v" + version
    described = git_describe(project, tag)
    if described is None:
        return version + "-unknown"
    if described.startswith(tag):
        return version + described[len(tag):]
    return version + "-g" + described  # no tag, as in a shallow clone: the hash alone


project_dir = Path(env.subst("$PROJECT_DIR"))  # noqa: F821
number = (project_dir / "version.txt").read_text(encoding="utf-8").strip()
major, minor, patch = number.split(".")
text = version_text(project_dir, number)

env.Append(  # noqa: F821
    CPPDEFINES=[
        ("DISLED_FW_VERSION_MAJOR", major),
        ("DISLED_FW_VERSION_MINOR", minor),
        ("DISLED_FW_VERSION_PATCH", patch),
        ("DISLED_FW_VERSION_STRING", env.StringifyMacro(text)),  # noqa: F821
    ]
)
print("Firmware version: %s" % text)
