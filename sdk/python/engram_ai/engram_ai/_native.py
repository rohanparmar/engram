"""Discovery and dynamic loading for the compiled Rust PyO3 kernel (`_engram_native`)."""

from __future__ import annotations

import importlib
import importlib.util
from pathlib import Path
from types import ModuleType
from typing import Any

_CACHED_INSTALLED: ModuleType | None = None
_TRIED_INSTALLED: bool = False
_CACHED_WORKSPACE: ModuleType | None = None
_TRIED_WORKSPACE: bool = False


def _load_so_file(so_path: Path) -> ModuleType | None:
    try:
        spec = importlib.util.spec_from_file_location("_engram_native", str(so_path))
        if spec is None or spec.loader is None:
            return None
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        if hasattr(module, "NativeKernel"):
            return module
    except Exception:
        return None
    return None


def load_native_module(
    *, force_reload: bool = False, include_workspace_build: bool = False
) -> ModuleType | None:
    """Attempt to import `_engram_native` compiled from `crates/engram-py`.

    Search order:
    1. Standard Python import (`_engram_native` or `engram_ai._engram_native`).
    2. Prebuilt extension `.so` / `.pyd` adjacent to `engram_ai/` or `sdk/python/engram_ai/`.
    3. When `include_workspace_build=True`, `<repo_root>/crates/engram-py/build/`.
    """
    global _CACHED_INSTALLED, _TRIED_INSTALLED, _CACHED_WORKSPACE, _TRIED_WORKSPACE

    if not _TRIED_INSTALLED or force_reload:
        _TRIED_INSTALLED = True
        _CACHED_INSTALLED = None
        for mod_name in ("_engram_native", "engram_ai._engram_native"):
            try:
                mod = importlib.import_module(mod_name)
                if hasattr(mod, "NativeKernel"):
                    _CACHED_INSTALLED = mod
                    break
            except Exception:
                continue

        if _CACHED_INSTALLED is None:
            pkg_dir = Path(__file__).resolve().parent
            for directory in (pkg_dir, pkg_dir.parent):
                if not directory.is_dir():
                    continue
                for pattern in ("_engram_native*.so", "_engram_native*.pyd", "libengram_py*.so"):
                    for candidate in sorted(directory.glob(pattern)):
                        loaded = _load_so_file(candidate)
                        if loaded is not None:
                            _CACHED_INSTALLED = loaded
                            break
                    if _CACHED_INSTALLED is not None:
                        break
                if _CACHED_INSTALLED is not None:
                    break

    if _CACHED_INSTALLED is not None or not include_workspace_build:
        return _CACHED_INSTALLED

    if not _TRIED_WORKSPACE or force_reload:
        _TRIED_WORKSPACE = True
        _CACHED_WORKSPACE = None
        pkg_dir = Path(__file__).resolve().parent
        for parent in pkg_dir.parents:
            rust_build = parent / "crates" / "engram-py" / "build"
            if rust_build.is_dir():
                for pattern in ("_engram_native*.so", "_engram_native*.pyd", "libengram_py*.so"):
                    for candidate in sorted(rust_build.glob(pattern)):
                        loaded = _load_so_file(candidate)
                        if loaded is not None:
                            _CACHED_WORKSPACE = loaded
                            break
                    if _CACHED_WORKSPACE is not None:
                        break
                break

    return _CACHED_WORKSPACE


def get_native_kernel_class(*, include_workspace_build: bool = False) -> type[Any] | None:
    """Return `_engram_native.NativeKernel` if compiled and loadable, else `None`."""
    mod = load_native_module(include_workspace_build=include_workspace_build)
    if mod is None:
        return None
    return getattr(mod, "NativeKernel", None)
