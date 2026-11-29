#!/bin/sh
# 正本はスキルの道具（.claude/skills/kasane/tools/quality.sh）
exec "$(cd "$(dirname "$0")/.." && pwd)/.claude/skills/kasane/tools/quality.sh" "$@"
