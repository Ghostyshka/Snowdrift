fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/snowdrift.ico");
        res.set("ProductName", "Snowdrift");
        res.set("FileDescription", "Snowdrift Desktop Snowfall Overlay");
        res.set("CompanyName", "Ghostyshka");
        res.set(
            "LegalCopyright",
            "Copyright (c) 2026 Ghostyshka (MIT License)",
        );
        res.set("OriginalFilename", "snowdrift.exe");
        res.set_manifest(
            r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="0.1.0.0" processorArchitecture="*" name="Ghostyshka.Snowdrift" type="win32"/>
  <description>Snowdrift Desktop Snowfall Overlay</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>"#,
        );
        res.compile().expect("Failed to compile Windows resources");
    }
}
