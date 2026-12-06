"""Adds (or replaces) a lyric effect in the shop: a name and colours on one of the motions the apps already draw
(glitch, rise, glow). It is listed in accounts/effects.json, which the server sends to the apps; deploy the account
Worker afterwards, no app update needed. A brand-new motion still needs one app update first.

    python scripts/add_effect.py ember --name "Ember" --note "Words rise like sparks" --motion rise --price 700 \
        --variant orange Orange FF9A3C --variant red Red FF5A4A

Removing: python scripts/add_effect.py ember --remove
"""
import argparse, json, os, re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIST = os.path.join(ROOT, "accounts", "effects.json")
BUILT_IN = {"lfx_classic", "lfx_glitch", "lfx_rise", "lfx_glow"}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("name_id", help="short id, lowercase letters/numbers/_ (the item becomes lfx_<id>)")
    p.add_argument("--name")
    p.add_argument("--note")
    p.add_argument("--motion", choices=["glitch", "rise", "glow"])
    p.add_argument("--price", type=int, default=700)
    p.add_argument("--tier", default="rare", choices=["common", "rare", "epic", "legendary"])
    p.add_argument("--variant", nargs=3, action="append", metavar=("ID", "LABEL", "RRGGBB"), default=[])
    p.add_argument("--remove", action="store_true")
    a = p.parse_args()

    fid = "lfx_" + a.name_id
    assert re.fullmatch(r"[a-z0-9_]{1,30}", a.name_id), "id: lowercase letters, numbers, _"
    assert fid not in BUILT_IN, "that id is a built-in effect"
    effects = json.load(open(LIST, encoding="utf-8")) if os.path.exists(LIST) else []
    effects = [e for e in effects if e["id"] != fid]
    if not a.remove:
        assert a.name and a.note and a.motion and a.variant, "--name, --note, --motion and at least one --variant are needed"
        for vid, _, hex_ in a.variant:
            assert re.fullmatch(r"[a-z0-9_]{1,20}", vid), f"variant id {vid}: lowercase letters, numbers, _"
            assert re.fullmatch(r"[0-9A-Fa-f]{6}", hex_), f"colour {hex_}: six hex digits, like FF9A3C"
        assert a.price > 0
        effects.append({"id": fid, "name": a.name, "note": a.note, "tier": a.tier, "price": a.price, "motion": a.motion,
                        "variants": [[v, label, h.upper()] for v, label, h in a.variant]})
    with open(LIST, "w", encoding="utf-8") as f:
        json.dump(effects, f, indent=1, ensure_ascii=False)
        f.write("\n")
    print(f"{fid} {'removed from' if a.remove else 'listed in'} accounts/effects.json; deploy the Worker to update the shop.")


if __name__ == "__main__":
    main()
