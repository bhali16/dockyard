use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    DockerUnavailable,
    PermissionDenied,
    NotFound,
    Conflict,
    InvalidArgument,
    CliMissing,
    Unsupported,
    Cancelled,
    Internal,
}

/// Structured error returned to the UI. Never contains secrets.
#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("{message}")]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    pub details: Option<String>,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: None,
        }
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidArgument, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }
}

pub type AppResult<T> = Result<T, AppError>;

// ---------- bollard error mapping ----------

const PERMISSION_HELP: &str = "Your user cannot access the Docker socket. Add your user to the \
`docker` group (sudo usermod -aG docker $USER), then log out and back in. \
Never chmod the socket to 666 and do not run this app as root.";

fn find_io_error<'a>(e: &'a (dyn std::error::Error + 'static)) -> Option<&'a std::io::Error> {
    let mut cur: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(err) = cur {
        if let Some(io) = err.downcast_ref::<std::io::Error>() {
            return Some(io);
        }
        cur = err.source();
    }
    None
}

fn map_io_error(e: &std::io::Error) -> AppError {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::PermissionDenied => AppError::new(
            ErrorCode::PermissionDenied,
            "Permission denied while accessing the Docker socket",
        )
        .with_details(PERMISSION_HELP),
        K::NotFound
        | K::ConnectionRefused
        | K::ConnectionReset
        | K::ConnectionAborted
        | K::BrokenPipe
        | K::UnexpectedEof
        | K::TimedOut => AppError::new(
            ErrorCode::DockerUnavailable,
            "Cannot reach the Docker daemon. Is Docker running?",
        )
        .with_details(e.to_string()),
        _ => AppError::internal(e.to_string()),
    }
}

/// Maps a bollard error to the UI-facing error.
pub fn map_bollard_error(e: &bollard::errors::Error) -> AppError {
    use bollard::errors::Error as E;
    match e {
        E::DockerResponseServerError {
            status_code,
            message,
        } => {
            let code = match *status_code {
                404 => ErrorCode::NotFound,
                409 => ErrorCode::Conflict,
                401 | 403 => ErrorCode::PermissionDenied,
                400 => ErrorCode::InvalidArgument,
                _ => ErrorCode::Internal,
            };
            AppError::new(code, message.clone())
        }
        E::SocketNotFoundError(path) => AppError::new(
            ErrorCode::DockerUnavailable,
            format!("Docker socket not found: {path}"),
        )
        .with_details("Start the Docker service, or set the socket path in Settings."),
        E::RequestTimeoutError => AppError::new(
            ErrorCode::DockerUnavailable,
            "The Docker daemon did not respond in time",
        ),
        E::IOError { err } => map_io_error(err),
        E::HyperLegacyError { err } => match find_io_error(err) {
            Some(io) => map_io_error(io),
            None => AppError::new(
                ErrorCode::DockerUnavailable,
                "Cannot reach the Docker daemon. Is Docker running?",
            )
            .with_details(err.to_string()),
        },
        E::HyperResponseError { err } => AppError::new(
            ErrorCode::DockerUnavailable,
            "Connection to Docker was lost",
        )
        .with_details(err.to_string()),
        other => AppError::internal(other.to_string()),
    }
}

impl From<bollard::errors::Error> for AppError {
    fn from(e: bollard::errors::Error) -> Self {
        map_bollard_error(&e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bollard::errors::Error as E;

    fn server(status: u16) -> E {
        E::DockerResponseServerError {
            status_code: status,
            message: "msg".into(),
        }
    }

    #[test]
    fn maps_http_statuses() {
        assert_eq!(AppError::from(server(404)).code, ErrorCode::NotFound);
        assert_eq!(AppError::from(server(409)).code, ErrorCode::Conflict);
        assert_eq!(
            AppError::from(server(403)).code,
            ErrorCode::PermissionDenied
        );
        assert_eq!(AppError::from(server(400)).code, ErrorCode::InvalidArgument);
        assert_eq!(AppError::from(server(500)).code, ErrorCode::Internal);
        assert_eq!(AppError::from(server(404)).message, "msg");
    }

    #[test]
    fn maps_io_errors() {
        let denied = E::IOError {
            err: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        };
        let e = AppError::from(denied);
        assert_eq!(e.code, ErrorCode::PermissionDenied);
        assert!(e.details.unwrap_or_default().contains("docker"));

        let refused = E::IOError {
            err: std::io::Error::from(std::io::ErrorKind::ConnectionRefused),
        };
        assert_eq!(AppError::from(refused).code, ErrorCode::DockerUnavailable);
        assert_eq!(
            AppError::from(E::SocketNotFoundError("/x".into())).code,
            ErrorCode::DockerUnavailable
        );
    }
}
