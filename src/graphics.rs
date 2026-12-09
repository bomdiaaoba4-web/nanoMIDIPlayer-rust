//! Backend selection is separate from application state so a failed native
//! graphics initialization can be retried in a fresh process (winit event loops
//! cannot safely be recreated in the same process).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Backend {
    Dx11,
    Dx11Warp,
    Dx12,
    Vulkan,
    OpenGl,
}

impl Backend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dx11 => "dx11",
            Self::Dx11Warp => "dx11-warp",
            Self::Dx12 => "dx12",
            Self::Vulkan => "vulkan",
            Self::OpenGl => "opengl",
        }
    }
}

pub const WINDOWS_BACKENDS: [Backend; 5] = [Backend::Dx11, Backend::Dx11Warp, Backend::Dx12, Backend::Vulkan, Backend::OpenGl];

pub fn parse_backend(args: &[String]) -> Result<Option<Backend>, String> {
    let mut selected = None;
    let mut seen = false;
    for arg in args {
        if arg == "--renderer" {
            return Err("Use --renderer=auto, --renderer=dx11, --renderer=dx11-warp, --renderer=dx12, --renderer=vulkan or --renderer=opengl.".into());
        }
        if let Some(value) = arg.strip_prefix("--renderer=") {
            if seen {
                return Err("Specify only one --renderer option.".into());
            }
            seen = true;
            selected = match value.to_ascii_lowercase().as_str() {
                "auto" => None,
                "dx11" | "directx11" | "d3d11" => Some(Backend::Dx11),
                "dx11-warp" | "warp" | "software" => Some(Backend::Dx11Warp),
                "dx12" | "directx12" => Some(Backend::Dx12),
                "vulkan" => Some(Backend::Vulkan),
                "opengl" | "glow" => Some(Backend::OpenGl),
                _ => return Err(format!("Unknown renderer: {value}. Use auto, dx11, dx11-warp, dx12, vulkan or opengl.")),
            };
        }
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|s| (*s).to_owned()).collect()
    }
    #[test]
    fn default_and_safe_mode_are_automatic() {
        assert_eq!(parse_backend(&[]).unwrap(), None);
        assert_eq!(parse_backend(&args(&["--safe-mode", "--debug"])).unwrap(), None);
        assert_eq!(parse_backend(&args(&["--renderer=auto"])).unwrap(), None);
    }
    #[test]
    fn explicit_backend_overrides_automatic_selection() {
        for backend in WINDOWS_BACKENDS {
            assert_eq!(parse_backend(&[format!("--renderer={}", backend.as_str())]).unwrap(), Some(backend));
        }
        assert_eq!(parse_backend(&args(&["--renderer=DirectX12"])).unwrap(), Some(Backend::Dx12));
    }
    #[test]
    fn rejects_ambiguous_and_invalid_arguments() {
        assert_eq!(parse_backend(&args(&["--renderer=dx11"])).unwrap(),Some(Backend::Dx11));
        assert!(parse_backend(&args(&["--renderer=unknown"])).is_err());
        assert!(parse_backend(&args(&["--renderer"])).is_err());
        assert!(parse_backend(&args(&["--renderer=auto", "--renderer=dx12"])).is_err());
    }
    #[test]
    fn windows_tries_directx_before_any_opengl_context() {
        assert_eq!(WINDOWS_BACKENDS, [Backend::Dx11, Backend::Dx11Warp, Backend::Dx12, Backend::Vulkan, Backend::OpenGl]);
    }
}
