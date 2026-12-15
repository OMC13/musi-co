"""Run as a helper process: python -m musico.plugin_probe <bundle.vst3>
Prints one line: {"musico_probe": {"plugins": [...], "error": "..."}}"""
import json
import sys


def main():
    path = sys.argv[1]
    out, errors = [], []
    try:
        import pedalboard as pb
    except Exception as e:
        print(json.dumps({"musico_probe": {"plugins": [], "error": f"Musi-Co's audio components are missing ({e}). Install them from Settings > Components."}}), flush=True)
        return
    from . import vst3fix
    try:
        names, _ = vst3fix.names(pb, path)
    except Exception as e:
        names = []
        errors.append(str(e))
    for name in names or [None]:
        try:
            p = vst3fix.load(pb, path, name or "")
            out.append({"name": p.name or (name or ""), "plugin_name": name or "", "is_instrument": bool(p.is_instrument),
                        "is_effect": bool(p.is_effect), "vendor": getattr(p, "manufacturer_name", "") or "",
                        "category": getattr(p, "category", "") or ""})
        except Exception as e:
            errors.append(str(e))
    err = "" if out else (" ".join(dict.fromkeys(errors))[:500] or "No plugin was found inside.")
    print(json.dumps({"musico_probe": {"plugins": out, "error": err}}), flush=True)


if __name__ == "__main__":
    main()
