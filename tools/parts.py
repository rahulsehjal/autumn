"""What belongs to the program, for pack.py and msix.py."""
# Only the text of this one is not in the repository, because it is not ours.
NOTICES = "licences/onnxruntime-ThirdPartyNotices.txt"
LEGAL = ["LICENSE", "THIRD-PARTY.md", "PRIVACY.md", "licences/Apache-2.0.txt", "licences/LIBRARIES.txt", "licences/RUST-CRATES.md", NOTICES,
         "assets/PlusJakartaSans-OFL.txt", "assets/Reicon-LICENSE.txt", "vendor/loqui-g2p/LICENSE", "vendor/loqui-g2p/NOTICE", "vendor/loqui-g2p/CHANGES.md", "vendor/loqui-g2p/data/LICENSE-misaki-Apache-2.0"]
# As they are in sherpa-onnx-v2.0.4-win-x64-shared-MT-Release-lib.tar.bz2, with their SHA-256.
DLLS = {
    "onnxruntime.dll": "7f66f939a881baf4f46a2216496798edf4a1429878b646d12674aa62f27d8a25",
    "onnxruntime_providers_shared.dll": "551d0e1fe4c227d8542314ba718d52f4379e0c7bfe729a37c59833a884e27b4d",
    "sherpa-onnx-c-api.dll": "31e8f5556639c8688dee865499f7684f40751bf4b7ffbc506bfdd5d1181991e4",
    "sherpa-onnx-cxx-api.dll": "2d5fe0c4ce08d9ef5d605580fa59d0a0bc0cb1b504ab1b65d50b2ab3efe98cee",
}
