"""AetherOS surfaces must stay a real, resolvable token system.

Checks the spec file against itself and against design/theme.toml:
1. the five documented materials and four rendering modes exist
2. every material names theme colour tokens that exist, never hex
3. application surfaces remain opaque and blur/reflection-free
4. only small floating controls may use a near-opaque treatment
5. every material documents a fallback, border, blur and contrast floor
"""

import os
import re
import tomllib
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MATERIALS = os.path.join(ROOT, "design", "materials.toml")
THEME = os.path.join(ROOT, "design", "theme.toml")
RUST = os.path.join(ROOT, "shell", "src", "materials.rs")

REQUIRED = ["glass-clear", "glass-regular", "glass-thick", "surface-solid", "glass-active"]
MODES = ["enhanced", "balanced", "lightweight", "instant"]
HEX = re.compile(r"#[0-9A-Fa-f]{6}\b")


def load():
    with open(MATERIALS, "rb") as handle:
        return tomllib.load(handle)


def theme_tokens():
    with open(THEME, "rb") as handle:
        theme = tomllib.load(handle)
    tokens = set()
    for mode in ("dark", "light"):
        tokens.update(theme.get("palette", {}).get(mode, {}).keys())
    return tokens


class Materials(unittest.TestCase):
    def test_five_materials_and_four_modes(self):
        doc = load()
        self.assertEqual(doc["schema"], 1)
        self.assertEqual(sorted(doc["material"]), sorted(REQUIRED))
        self.assertEqual(sorted(doc["mode"]), sorted(MODES))
        for name in MODES:
            mode = doc["mode"][name]
            for key in ("label", "blur-px", "reflection", "transition-ms", "opacity-boost"):
                self.assertIn(key, mode, f"{name} missing {key}")

    def test_no_colour_literals(self):
        text = open(MATERIALS, encoding="utf-8").read()
        self.assertIsNone(HEX.search(text), "materials.toml must name tokens, not hex")

    def test_tokens_resolve(self):
        doc, tokens = load(), theme_tokens()
        for name, material in doc["material"].items():
            for key in ("fill", "border"):
                self.assertIn(material[key], tokens, f"{name}.{key} is not a theme colour token")

    def test_each_material_is_documented(self):
        doc = load()
        for name, material in doc["material"].items():
            for key in ("role", "opacity", "border-opacity", "highlight-opacity",
                        "blur-px", "fallback-opacity", "min-text-contrast"):
                self.assertIn(key, material, f"{name} missing {key}")
            self.assertGreaterEqual(material["min-text-contrast"], 4.5)
            self.assertGreaterEqual(material["fallback-opacity"]["dark"], 0.9)

    def test_working_surfaces_are_opaque_and_blur_free(self):
        doc = load()
        materials = doc["material"]
        for name in ("glass-regular", "glass-thick", "glass-active", "surface-solid"):
            self.assertEqual(materials[name]["opacity"]["dark"], 1.0, name)
            self.assertEqual(materials[name]["opacity"]["light"], 1.0, name)
            self.assertEqual(materials[name]["blur-px"], 0, name)
            self.assertEqual(materials[name]["highlight-opacity"]["dark"], 0.0, name)
            self.assertEqual(materials[name]["highlight-opacity"]["light"], 0.0, name)
        for mode in doc["mode"].values():
            self.assertEqual(mode["blur-px"], 0)
            self.assertEqual(mode["reflection"], 0.0)

    def test_only_small_floating_controls_may_be_near_opaque(self):
        clear = load()["material"]["glass-clear"]
        self.assertGreaterEqual(clear["opacity"]["dark"], 0.95)
        self.assertGreaterEqual(clear["opacity"]["light"], 0.95)
        self.assertEqual(clear["blur-px"], 0)

    def test_shell_reads_the_spec(self):
        rust = open(RUST, encoding="utf-8").read()
        self.assertIn("materials.toml", rust)
        for name in REQUIRED:
            self.assertIn(name, rust, f"{name} is painted by the shell")


if __name__ == "__main__":
    unittest.main(verbosity=2)
