"""Makes the package for the Microsoft Store:

    python tools/msix.py <folder with autumn.exe> <folder with the logos>

It goes to dist/Autumn-<version>-x64.msix. The Store signs it, so nobody else has
to. The name and the publisher are those that Partner Center shows under "Product
identity"; whoever has another account there gives their own:

    --identity <Name> --publisher <CN=...> --by <PublisherDisplayName> --title <reserved name>

It needs makeappx.exe and makepri.exe from the Windows SDK (KIT names its folder)."""
import argparse, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path
from parts import DLLS, LEGAL, NOTICES
from xml.sax.saxutils import escape, quoteattr

ROOT = Path(__file__).resolve().parent.parent
ELSEWHERE = """The notices for the software inside ONNX Runtime 1.28.2, as Microsoft has written them:
https://github.com/microsoft/onnxruntime/blob/v1.28.2/ThirdPartyNotices.txt
"""
MANIFEST = """<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10" xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10" xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10" xmlns:desktop="http://schemas.microsoft.com/appx/manifest/desktop/windows10" xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities" IgnorableNamespaces="uap uap10 desktop rescap">
  <Identity Name={identity} Publisher={publisher} Version="{version}" ProcessorArchitecture="x64" />
  <Properties>
    <DisplayName>{title}</DisplayName>
    <PublisherDisplayName>{by}</PublisherDisplayName>
    <Logo>Assets\\StoreLogo.png</Logo>
    <Description>{about}</Description>
  </Properties>
  <Dependencies>
    <!-- Windows 11: nobody has tried her on Windows 10. -->
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.22000.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources>
    <Resource Language="en-us" />
  </Resources>
  <Applications>
    <Application Id="Autumn" Executable="autumn.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="Autumn" Description={about_quoted} BackgroundColor="transparent" Square150x150Logo="Assets\\Square150x150Logo.png" Square44x44Logo="Assets\\Square44x44Logo.png">
        <uap:DefaultTile Wide310x150Logo="Assets\\Wide310x150Logo.png" Square71x71Logo="Assets\\Square71x71Logo.png" Square310x310Logo="Assets\\Square310x310Logo.png" ShortName="Autumn" />
      </uap:VisualElements>
      <Extensions>
        <!-- "Start with Windows" in her settings (guard.rs). It is off until the user wants it. -->
        <desktop:Extension Category="windows.startupTask" Executable="autumn.exe" EntryPoint="Windows.FullTrustApplication" uap10:Parameters="--quiet">
          <desktop:StartupTask TaskId="AutumnStartup" Enabled="false" DisplayName="Autumn" />
        </desktop:Extension>
      </Extensions>
    </Application>
  </Applications>
  <Capabilities>
    <!-- The AI that the user has chosen, and the files for hearing and speaking. -->
    <Capability Name="internetClient" />
    <!-- An AI on another PC at home. -->
    <Capability Name="privateNetworkClientServer" />
    <!-- She reads the names of buttons in other programs, clicks and types there. -->
    <rescap:Capability Name="runFullTrust" />
    <!-- To hear the user. -->
    <DeviceCapability Name="microphone" />
  </Capabilities>
</Package>
"""

p = argparse.ArgumentParser()
p.add_argument("built", type=Path)
p.add_argument("logos", type=Path)
p.add_argument("--identity", default="RahulSehjal.AutumnAIVoiceAssistant")
p.add_argument("--publisher", default="CN=A1C40E61-949E-41FC-992C-60D19169290E")
p.add_argument("--by", default="Rahul Sehjal")
p.add_argument("--title", default="Autumn: AI Voice Assistant")
a = p.parse_args()

kits = [Path(os.environ["KIT"])] if "KIT" in os.environ else sorted(Path(os.environ.get("ProgramFiles(x86)", "C:/")).glob("Windows Kits/10/bin/10.*/x64"), reverse=True)
kit = next((k for k in kits if (k / "makeappx.exe").is_file()), None) or sys.exit("makeappx.exe is missing. It comes with the Windows SDK; KIT=<folder> says where it is.")
if str(Path.home()).encode() in (a.built / "autumn.exe").read_bytes():
    sys.exit(f"{Path.home()} stands in autumn.exe. Please build it with tools/pack.py --build.")
version = re.search(r'^version = "(.+?)"', (ROOT / "Cargo.toml").read_text("utf8"), re.M)[1]
about = "Say what you want, and Autumn does it on your PC."
to = ROOT / "dist" / f"Autumn-{version}-x64.msix"
to.parent.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory() as there:
    stage = Path(there) / "package"
    (stage / "Assets").mkdir(parents=True)
    for f in ["autumn.exe", *DLLS]:
        shutil.copy2(a.built / f, stage / f)
    for f in LEGAL:
        (stage / "legal" / f).parent.mkdir(parents=True, exist_ok=True)
        if f == NOTICES and not (ROOT / f).is_file():
            # tools/pack.py says where it is. Without it, the package names the place.
            (stage / "legal" / f).write_text(ELSEWHERE, "utf8")
            print(f"{f} is missing, so the package only says where it is")
            continue
        shutil.copy2(ROOT / f, stage / "legal" / f)
    for f in a.logos.glob("*.png"):
        shutil.copy2(f, stage / "Assets" / f.name)
    # For Windows, a fourth number belongs to the Store.
    text = MANIFEST.format(identity=quoteattr(a.identity), publisher=quoteattr(a.publisher), version=version + ".0", title=escape(a.title), by=escape(a.by), about=escape(about), about_quoted=quoteattr(about))
    (stage / "AppxManifest.xml").write_text(text, "utf8")
    run = lambda tool, *args: subprocess.run([kit / tool, *map(str, args)], check=True, stdout=subprocess.DEVNULL)
    # Which picture is for which size of the screen.
    run("makepri.exe", "createconfig", "/cf", Path(there) / "pri.xml", "/dq", "en-US", "/pv", "10.0.0", "/o")
    # Otherwise the large pictures go to files of their own, which only a bundle uses.
    config = Path(there) / "pri.xml"
    config.write_text(re.sub(r"<packaging>.*?</packaging>", "", config.read_text("utf-8-sig"), flags=re.S), "utf8")
    run("makepri.exe", "new", "/pr", stage, "/cf", Path(there) / "pri.xml", "/mn", stage / "AppxManifest.xml", "/of", stage / "resources.pri", "/o")
    run("makeappx.exe", "pack", "/d", stage, "/p", to, "/o")
print(f"{to.relative_to(ROOT)}, {to.stat().st_size / 1e6:.1f} MB, {a.identity} {version}.0")
