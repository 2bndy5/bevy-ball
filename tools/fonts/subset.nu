# Make the game's font: download Meslo from Nerd Fonts and keep only what the game uses.
#
# Needs Python. `fonttools` goes into `tools/fonts/.venv`, not your own Python packages.
const VERSION = "v3.4.0"
const FILE = "MesloLGSNerdFontPropo-Regular.ttf"
const SHA256 = "020cd88f43f8e65a17402ae07e3d0170d5b00d782c5a4f514e4ad68aea12586b"

def main [] {
    let venv = "tools/fonts/.venv"
    let source = $"($venv)/($FILE)"
    let python = if $nu.os-info.name == "windows" {
        $"($venv)/Scripts/python.exe"
    } else {
        $"($venv)/bin/python"
    }
    if not ($python | path exists) {
        let system = if (which python3 | is-not-empty) { "python3" } else { "python" }
        ^$system -m venv $venv
    }
    ^$python -m pip install --quiet --disable-pip-version-check "fonttools==4.69.1"

    if not ($source | path exists) {
        let url = $"https://raw.githubusercontent.com/ryanoasis/nerd-fonts/($VERSION)/patched-fonts/Meslo/S/Regular/($FILE)"
        http get --raw $url | save --raw $source
    }
    let hash = open --raw $source | hash sha256
    if $hash != $SHA256 {
        error make { msg: $"($source) isn't the expected font \(SHA-256 ($hash)\)." }
    }

    let out = "assets/fonts/MesloLGS-bevy-ball.ttf"
    ^$python tools/fonts/subset.py $source src/icons.rs $out
    print $"Wrote ($out): (ls $out | get 0.size)"
}
