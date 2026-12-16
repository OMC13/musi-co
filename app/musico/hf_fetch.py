"""Download one Hugging Face model in a process of its own.

Musi-Co runs this instead of downloading inside the app, so Stop ends the download at once, and a download
that stops moving (a dropped connection, a stuck server) can be closed and started again. Hugging Face keeps the
parts that already arrived, so every new try goes on where the last one stopped.

    python -m musico.hf_fetch '{"repo": "...", "dest": "...", "allow": [...], "result": "...json"}'
"""
import json
import sys
from pathlib import Path


def main() -> int:
    a = json.loads(sys.argv[1])
    out = Path(a["result"])
    try:
        from huggingface_hub import snapshot_download
        snapshot_download(repo_id=a["repo"], local_dir=a["dest"], allow_patterns=a.get("allow") or None,
                          max_workers=int(a.get("workers", 4)))
    except BaseException as e:  # noqa: BLE001 - the parent turns this into a plain message
        out.write_text(json.dumps({"error": f"{type(e).__name__}: {e}"[:2000]}))
        return 2
    out.write_text(json.dumps({"done": True}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
