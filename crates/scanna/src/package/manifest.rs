use super::{CONSOLE, DESKTOP, PackageError, content_type};
use object::{
    Object, ObjectKind,
    pe::{IMAGE_SUBSYSTEM_WINDOWS_CUI, IMAGE_SUBSYSTEM_WINDOWS_GUI},
    read::pe::{ImageNtHeaders, ImageOptionalHeader},
};
use std::collections::BTreeMap;

#[cfg(target_pointer_width = "32")]
use object::read::pe::PeFile32 as Executable;
#[cfg(target_pointer_width = "64")]
use object::read::pe::PeFile64 as Executable;

fn architecture() -> Result<(&'static str, object::Architecture), PackageError> {
    match std::env::consts::ARCH {
        "x86_64" => Ok(("x64", object::Architecture::X86_64)),
        "aarch64" => Ok(("arm64", object::Architecture::Aarch64)),
        "x86" => Ok(("x86", object::Architecture::I386)),
        other => Err(PackageError::Architecture(other)),
    }
}

fn application(desktop: bool) -> String {
    let (id, path, visibility, extension) = if desktop {
        ("Scanna", DESKTOP, "", "")
    } else {
        (
            "Console",
            CONSOLE,
            r#" AppListEntry="none""#,
            r#"<Extensions>
        <uap5:Extension Category="windows.appExecutionAlias">
          <uap5:AppExecutionAlias desktop4:Subsystem="console">
            <uap5:ExecutionAlias Alias="scanna-cli.exe" />
          </uap5:AppExecutionAlias>
        </uap5:Extension>
      </Extensions>"#,
        )
    };
    let instances = if desktop {
        ""
    } else {
        r#" desktop4:SupportsMultipleInstances="true""#
    };
    let executable = path.replace('/', "\\");
    format!(
        r#"<Application Id="{id}" Executable="{executable}" EntryPoint="Windows.FullTrustApplication"{instances}>
      <uap:VisualElements DisplayName="Scanna" Description="Local scanning and document assembly"
        Square150x150Logo="Assets\Square150.png" Square44x44Logo="Assets\Square44.png"
        BackgroundColor="transparent"{visibility} />
      {extension}
    </Application>"#
    )
}

pub(super) fn generate(
    publisher: &str,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<String, PackageError> {
    if publisher.trim().is_empty() || publisher.chars().any(char::is_control) {
        return Err(PackageError::Publisher);
    }
    let publisher = quick_xml::escape::escape(publisher);
    let version = env!("CARGO_PKG_VERSION");
    let (processor, architecture) = architecture()?;
    let mut applications = String::new();
    for (name, data) in files {
        content_type(name)?;
        if !matches!(name.as_str(), CONSOLE | DESKTOP) {
            continue;
        }
        let desktop = name == DESKTOP;
        let expected = if desktop {
            IMAGE_SUBSYSTEM_WINDOWS_GUI
        } else {
            IMAGE_SUBSYSTEM_WINDOWS_CUI
        };
        let executable = Executable::parse(data.as_slice())
            .map_err(|error| PackageError::InvalidBinary(name.clone(), error))?;
        if executable.kind() != ObjectKind::Executable
            || executable.architecture() != architecture
            || executable.nt_headers().optional_header().subsystem() != expected
        {
            return Err(PackageError::Payload(name.clone()));
        }
        applications.push_str(&application(desktop));
    }
    if applications.is_empty() {
        return Err(PackageError::MissingExecutable);
    }
    Ok(format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap5="http://schemas.microsoft.com/appx/manifest/uap/windows10/5"
  xmlns:desktop4="http://schemas.microsoft.com/appx/manifest/desktop/windows10/4"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap uap5 desktop4 rescap">
  <Identity Name="GGLinnk.Scanna" Publisher="{publisher}" Version="{version}.0" ProcessorArchitecture="{processor}" />
  <Properties>
    <DisplayName>Scanna</DisplayName>
    <PublisherDisplayName>GGLinnk</PublisherDisplayName>
    <Logo>Assets\Store.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26300.0" />
  </Dependencies>
  <Resources><Resource Language="en-US" /></Resources>
  <Applications>
    {applications}
  </Applications>
  <Capabilities><rescap:Capability Name="runFullTrust" /></Capabilities>
</Package>"#
    ))
}
