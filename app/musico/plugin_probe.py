"""Run as a helper process: python -m musico.plugin_probe <bundle.vst3>
Prints one line: {"musico_probe": {"plugins": [...], "error": "..."}}"""
import json
import sys


def _load(pb, path, name):
    kw = {"plugin_name": name} if name else {}
    try:  # some plugins (big synths like Surge XT) need more than pedalboard's default 10 s to start
        return pb.load_plugin(path, initialization_timeout=30, **kw)
    except TypeError:
        return pb.load_plugin(path, **kw)


def main():
    path = sys.argv[1]
    out, errors = [], []
    try:
        import pedalboard as pb
    except Exception as e:
        print(json.dumps({"musico_probe": {"plugins": [], "error": f"Musi-Co's audio components are missing ({e}). Install them from Settings > Components."}}), flush=True)
        return
    try:
        names = pb.VST3Plugin.get_plugin_names_for_file(path)
    except Exception as e:
        names, first = [], str(e)
        errors.append(first)
    for name in names or [None]:
        try:
            p = _load(pb, path, name)
            out.append({"name": p.name or (name or ""), "plugin_name": name or "", "is_instrument": bool(p.is_instrument),
                        "is_effect": bool(p.is_effect), "vendor": getattr(p, "manufacturer_name", "") or "",
                        "category": getattr(p, "category", "") or ""})
        except Exception as e:
            errors.append(f"{name or 'plugin'}: {e}")
    err = "" if out else ("; ".join(dict.fromkeys(errors))[:400] or "No plugin was found inside.")
    print(json.dumps({"musico_probe": {"plugins": out, "error": err}}), flush=True)


if __name__ == "__main__":
    main()
