"""Run as a helper process: python -m musico.plugin_probe <bundle.vst3>  -> prints JSON."""
import json
import sys

import pedalboard as pb


def main():
    path = sys.argv[1]
    out = []
    try:
        names = pb.VST3Plugin.get_plugin_names_for_file(path)
    except Exception:
        names = []
    for name in names or [None]:
        try:
            p = pb.load_plugin(path, plugin_name=name) if name else pb.load_plugin(path)
            out.append({"name": p.name, "plugin_name": name or "", "is_instrument": bool(p.is_instrument),
                        "is_effect": bool(p.is_effect), "vendor": getattr(p, "manufacturer_name", "") or "",
                        "category": getattr(p, "category", "") or ""})
        except Exception as e:
            print("probe failed:", e, file=sys.stderr)
    print(json.dumps(out))


if __name__ == "__main__":
    main()
