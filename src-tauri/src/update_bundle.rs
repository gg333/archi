use crate::archive::ArchiveError;

// The CLI can sign a tarball without including the version in its trusted comment.
// Bind the advertised version to the already verified package before any replacement.
pub fn verify_bundle(bytes: &[u8], version: &str) -> Result<u64, ArchiveError> {
    use std::{io::Read, path::Path};
    let invalid = || {
        ArchiveError::new("update_invalid","The signed package does not match this Archi release. Your installation has not changed.")
    };
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    let mut found = false;
    let mut expanded = 0u64;
    for entry in archive.entries().map_err(|_| invalid())? {
        let entry = entry.map_err(|_| invalid())?;
        let path = entry.path().map_err(|_| invalid())?;
        if !path.starts_with("Archi.app")
            || path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(invalid());
        }
        let kind = entry.header().entry_type();
        if !kind.is_file() && !kind.is_dir() {
            return Err(invalid());
        }
        expanded = expanded.checked_add(entry.size()).ok_or_else(invalid)?;
        if path.as_ref() != Path::new("Archi.app/Contents/Info.plist") {
            continue;
        }
        if found || !entry.header().entry_type().is_file() || entry.size() > 1024 * 1024 {
            return Err(invalid());
        }
        let mut data = Vec::new();
        entry
            .take(1024 * 1024)
            .read_to_end(&mut data)
            .map_err(|_| invalid())?;
        let info = plist::Value::from_reader(std::io::Cursor::new(data)).map_err(|_| invalid())?;
        let fields = info.as_dictionary().ok_or_else(invalid)?;
        if fields
            .get("CFBundleShortVersionString")
            .and_then(plist::Value::as_string)
            != Some(version)
            || fields
                .get("CFBundleIdentifier")
                .and_then(plist::Value::as_string)
                != Some("com.nitivar.archi")
        {
            return Err(invalid());
        }
        found = true;
    }
    found.then_some(expanded).ok_or_else(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_identity_and_version_must_match() {
        let info=br#"<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.nitivar.archi</string><key>CFBundleShortVersionString</key><string>0.9.0</string></dict></plist>"#;
        let mut package = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        let mut header = tar::Header::new_gnu();
        header.set_size(info.len() as u64);
        package
            .append_data(&mut header, "Archi.app/Contents/Info.plist", &info[..])
            .unwrap();
        let package = package.into_inner().unwrap().finish().unwrap();
        assert_eq!(verify_bundle(&package, "0.9.0").unwrap(), info.len() as u64);
        assert!(verify_bundle(&package, "1.0.0").is_err());
        assert!(verify_bundle(b"incomplete", "0.9.0").is_err());
    }
}
