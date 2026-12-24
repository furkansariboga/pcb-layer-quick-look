#!/usr/bin/env python3
"""Writes the Info.plist files of the app and its two extensions.

usage: make-plists.py <version> <output directory>

The list of file types is needed in three places, so it is kept here once.
"""
import plistlib
import sys

# Only shown in the About window.
DEVELOPER = 'Furkan "Asil" Sarıboğa'
YEAR = 2026  # of this version

ID = "io.github.furkansariboga.PCBLayerQuickLook"

# Names, descriptions and extensions. macOS has no type for these files, so the
# app brings its own. The README says which extensions are not here, and why.
FORMATS = [
    ("pcb-layer", "Circuit board layer (Gerber)",
     ["gbr", "ger", "gerber", "art", "pho", "gtl", "gbl", "gts", "gbs", "gto", "gbo", "gtp", "gbp", "gko", "gm1", "gml", "g1", "g2", "g3", "g4"]),
    ("pcb-drill", "Circuit board drill file (Excellon)", ["drl", "xln", "exc", "ncd"]),
]


def own(name):
    return f"io.github.furkansariboga.{name}"


def common(name, identifier, version, kind):
    return {
        "CFBundleDevelopmentRegion": "en",
        "CFBundleDisplayName": "PCB Layer Quick Look",
        "CFBundleExecutable": name,
        "CFBundleIdentifier": identifier,
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleLocalizations": ["en", "tr"],
        "CFBundleName": "PCB Layer Quick Look",
        "CFBundlePackageType": kind,
        "CFBundleShortVersionString": version,
        "CFBundleSupportedPlatforms": ["MacOSX"],
        "CFBundleVersion": version,
        "LSMinimumSystemVersion": "10.15",
        "NSHumanReadableCopyright": "MIT License",
    }


def extension(name, version, point, principal, attributes):
    info = common(name, f"{ID}.{name}", version, "XPC!")
    info["NSExtension"] = {
        "NSExtensionPointIdentifier": point,
        "NSExtensionPrincipalClass": principal,
        "NSExtensionAttributes": attributes,
    }
    return info


def main():
    version, output = sys.argv[1:]
    types = [own(key) for key, _, _ in FORMATS]
    app = common("PCBLayerQuickLook", ID, version, "APPL")
    app.update({
        "CFBundleIconFile": "AppIcon",
        "NSHumanReadableCopyright": f"© {YEAR} {DEVELOPER}",
        "LSApplicationCategoryType": "public.app-category.utilities",
        "NSHighResolutionCapable": True,
        "NSPrincipalClass": "NSApplication",
        "NSSupportsAutomaticGraphicsSwitching": True,
        "CFBundleDocumentTypes": [{
            "CFBundleTypeName": "Circuit board file",
            "CFBundleTypeRole": "Viewer",
            "LSHandlerRank": "Alternate",  # never becomes the default by itself
            "LSItemContentTypes": types,
        }],
        "UTImportedTypeDeclarations": [{
            "UTTypeIdentifier": own(key),
            "UTTypeDescription": description,
            "UTTypeConformsTo": ["public.data"],
            "UTTypeTagSpecification": {"public.filename-extension": extensions},
        } for key, description, extensions in FORMATS],
    })
    plists = {
        "App": app,
        "Preview": extension("Preview", version, "com.apple.quicklook.preview", "PreviewViewController",
                             {"QLSupportedContentTypes": types, "QLSupportsSearchableItems": False}),
        "Thumbnail": extension("Thumbnail", version, "com.apple.quicklook.thumbnail", "ThumbnailProvider",
                               {"QLSupportedContentTypes": types, "QLThumbnailMinimumDimension": 16}),
    }
    for name, content in plists.items():
        with open(f"{output}/{name}-Info.plist", "wb") as f:
            plistlib.dump(content, f)


main()
