
/// Middleware: every route behind it needs a valid bearer token.
pub async fn authenticate(
    State(app): State<App>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let token = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    match token {
        Some(token) if app.auth.accepts(token).await => Ok(next.run(request).await),
        _ => Err(ApiError::Unauthorized),
    }
}
