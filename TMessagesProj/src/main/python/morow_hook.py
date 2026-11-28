"""
morowHook: Safe morowGram plugin API built alongside exteraHook / plugins-pysdk.
Provides read/write access to morowGram options and safe Rust utilities (URL cleaning,
anti-phishing link inspection, SHA-256 verification) with strict isolation of private keys
and user encrypted storage.
"""

from java import jclass


def _bridge():
    return jclass("lol.morow.gram.rust.MorowRustBridge")


def _config():
    return jclass("lol.morow.gram.config.MorowConfig").INSTANCE


def clean_url(url: str) -> str:
    """Strip tracking parameters (utm_*, fbclid, igshid, etc.) via Rust text_engine."""
    return str(_bridge().nativeCleanUrl(str(url)))


def inspect_link(url: str, display_text: str | None = None) -> str:
    """Inspect a link for punycode, mismatched display URL, or dangerous executables."""
    return str(_bridge().nativeInspectLinkJson(str(url), display_text))


def sha256_file(path: str) -> str:
    """Compute SHA-256 hex digest of a file via Rust tile_cache_verify."""
    return str(_bridge().nativeSha256File(str(path)))


def get_custom_save_path() -> str:
    return str(_config().CUSTOM_SAVE_PATH)


def is_doh_enabled() -> bool:
    return bool(_config().getDohEnabled())


def is_monet_enabled() -> bool:
    return bool(_config().getUseMonetTheme())
