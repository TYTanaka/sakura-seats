use std::net::SocketAddr;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use tower_http::services::{ServeDir, ServeFile};

use crate::{
    application::{
        App, Approval, BUYER_SESSION_SECONDS, Contact, Fault, HoldRequest, LoginCode, LoginRequest,
        MoveSeats, PaymentConsent, Schedule, SeatChange, ShareRequest,
    },
    domain::Party,
    infrastructure::security::{is_token, token},
};

type Result<T> = std::result::Result<T, Fault>;

pub fn router(app: App) -> Router {
    Router::new()
        .route_service("/", ServeFile::new("web/dist/index.html"))
        .route_service("/buy", ServeFile::new("web/dist/tickets.html"))
        .route_service("/checkout/{token}", ServeFile::new("web/dist/tickets.html"))
        .route_service("/history", ServeFile::new("web/dist/tickets.html"))
        .route_service("/order/{token}", ServeFile::new("web/dist/tickets.html"))
        .route_service("/ticket/{token}", ServeFile::new("web/dist/tickets.html"))
        .nest_service("/assets", ServeDir::new("web/dist/assets"))
        .route("/health", get(health))
        .route("/api/availability", get(availability))
        .route("/api/hold", post(hold))
        .route("/api/checkout/{token}", get(checkout))
        .route("/api/checkout/{token}/contact", post(checkout_contact))
        .route("/api/checkout/{token}/pay", post(demo_pay))
        .route("/api/auth/request", post(login_request))
        .route("/api/auth/verify", post(login_code))
        .route("/api/auth/cancel", post(cancel_login))
        .route("/api/auth/logout", post(logout))
        .route("/api/history", get(history))
        .route("/api/order/{token}", get(order))
        .route("/api/order/{token}/tickets/{position}/qr", get(order_qr))
        .route("/api/order/{token}/tickets/{position}/share", post(share))
        .route("/api/ticket/{token}", get(shared))
        .route("/api/ticket/{token}/qr", get(shared_qr))
        .route("/staff", get(staff_page))
        .route("/staff/api/dashboard", get(dashboard))
        .route("/staff/api/seats", get(staff_seats))
        .route("/staff/api/seats/{id}", post(change_seat))
        .route("/staff/api/schedule", post(schedule))
        .route("/staff/api/preview", get(preview))
        .route("/staff/api/approve", post(approve))
        .route("/staff/api/orders", post(staff_orders))
        .route("/staff/api/orders/{id}/seats", post(move_seats))
        .route(
            "/staff/api/orders/{id}/tickets/{position}/admit",
            post(manual_check_in),
        )
        .route("/staff/api/scan", post(scan))
        .route(
            "/staff/api/scan/photo",
            post(scan_photo).layer(DefaultBodyLimit::max(6_000_000)),
        )
        .route("/staff/api/mail", get(demo_mail))
        .route("/staff/api/mail/{id}/attachment", get(demo_attachment))
        .layer(DefaultBodyLimit::max(32_768))
        .layer(middleware::from_fn_with_state(app.clone(), protect))
        .with_state(app)
}

impl IntoResponse for Fault {
    fn into_response(self) -> Response {
        (
            StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(self),
        )
            .into_response()
    }
}

async fn protect(State(app): State<App>, mut request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    let expected = app.origin().split_once("://").map(|(_, host)| host);
    let alias = expected
        .and_then(|host| host.strip_prefix("localhost:"))
        .map(|port| format!("127.0.0.1:{port}"));
    if app.demo() && (host.is_none() || (host != expected && host != alias.as_deref())) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    if request.method() != Method::GET && request.method() != Method::HEAD {
        let origin = request
            .headers()
            .get(header::ORIGIN)
            .and_then(|value| value.to_str().ok());
        let local_alias = alias.map(|host| format!("http://{host}"));
        if origin
            .is_some_and(|origin| origin != app.origin() && Some(origin) != local_alias.as_deref())
        {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    let path = request.uri().path();
    let is_public_landing = path == "/";
    let is_asset = path.starts_with("/assets/");
    if path == "/staff" || path.starts_with("/staff/") {
        let access = request
            .headers()
            .get("cf-access-jwt-assertion")
            .and_then(|value| value.to_str().ok());
        let actor = match app.actor(access).await {
            Ok(actor) => actor,
            Err(error) => return error.into_response(),
        };
        request.extensions_mut().insert(Actor(actor));
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    if !is_asset {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        if app.demo() || !is_public_landing {
            headers.insert(
                "x-robots-tag",
                HeaderValue::from_static("noindex, nofollow"),
            );
        }
    }
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
        "default-src 'self'; img-src 'self' data:; media-src 'self' blob:; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"
    ));
    response
}

#[derive(Clone)]
struct Actor(String);

const BUYER_COOKIE: &str = "ticket_session";
const LOGIN_COOKIE: &str = "ticket_login";

fn cookie_name(app: &App, name: &str) -> String {
    if app.origin().starts_with("https://") {
        format!("__Host-{name}")
    } else {
        name.to_owned()
    }
}

fn cookie_value<'a>(app: &App, headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let name = cookie_name(app, name);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .find_map(|(key, value)| (key == name && is_token(value)).then_some(value))
}

fn set_cookie(app: &App, name: &str, value: &str, max_age: i64) -> HeaderValue {
    let name = cookie_name(app, name);
    let secure = if app.origin().starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    HeaderValue::from_str(&format!(
        "{name}={value}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}"
    ))
    .expect("cookie names and values are generated by the server")
}

async fn health(State(app): State<App>) -> Result<StatusCode> {
    app.health().await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn availability(
    State(app): State<App>,
    Query(party): Query<Party>,
) -> Result<impl IntoResponse> {
    Ok(Json(app.availability(party).await?))
}
async fn hold(
    State(app): State<App>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<HoldRequest>,
) -> Result<impl IntoResponse> {
    let login = cookie_value(&app, &headers, BUYER_COOKIE);
    Ok(Json(
        app.hold(input, &client.ip().to_string(), login).await?,
    ))
}
async fn checkout(
    State(app): State<App>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Result<impl IntoResponse> {
    Ok(Json(
        app.checkout(&key, cookie_value(&app, &headers, BUYER_COOKIE))
            .await?,
    ))
}
async fn checkout_contact(
    State(app): State<App>,
    Path(key): Path<String>,
    headers: HeaderMap,
    Json(input): Json<Contact>,
) -> Result<StatusCode> {
    app.checkout_contact(&key, input, cookie_value(&app, &headers, BUYER_COOKIE))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn demo_pay(
    State(app): State<App>,
    Path(key): Path<String>,
    headers: HeaderMap,
    Json(input): Json<PaymentConsent>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        app.demo_pay(&key, input, cookie_value(&app, &headers, BUYER_COOKIE))
            .await?,
    ))
}
async fn login_request(
    State(app): State<App>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<LoginRequest>,
) -> Result<impl IntoResponse> {
    let browser = cookie_value(&app, &headers, LOGIN_COOKIE).map_or_else(token, str::to_owned);
    let sent = app
        .request_login(input, &browser, &client.ip().to_string())
        .await?;
    Ok((
        [(
            header::SET_COOKIE,
            set_cookie(&app, LOGIN_COOKIE, &browser, 600),
        )],
        Json(sent),
    ))
}
async fn login_code(
    State(app): State<App>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<LoginCode>,
) -> Result<impl IntoResponse> {
    let browser = cookie_value(&app, &headers, LOGIN_COOKIE);
    let previous = cookie_value(&app, &headers, BUYER_COOKIE);
    let (login, email) = app
        .verify_login(input, browser, previous, &client.ip().to_string())
        .await?;
    Ok((
        [(
            header::SET_COOKIE,
            set_cookie(&app, BUYER_COOKIE, &login, BUYER_SESSION_SECONDS),
        )],
        Json(serde_json::json!({ "email": email })),
    ))
}
async fn cancel_login(State(app): State<App>, headers: HeaderMap) -> Result<StatusCode> {
    app.cancel_login(cookie_value(&app, &headers, LOGIN_COOKIE))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn logout(State(app): State<App>, headers: HeaderMap) -> Result<Response> {
    app.logout(
        cookie_value(&app, &headers, BUYER_COOKIE),
        cookie_value(&app, &headers, LOGIN_COOKIE),
    )
    .await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    for name in [BUYER_COOKIE, LOGIN_COOKIE] {
        response
            .headers_mut()
            .append(header::SET_COOKIE, set_cookie(&app, name, "", 0));
    }
    Ok(response)
}
async fn history(State(app): State<App>, headers: HeaderMap) -> Result<impl IntoResponse> {
    Ok(Json(
        app.history(cookie_value(&app, &headers, BUYER_COOKIE))
            .await?,
    ))
}
async fn order(State(app): State<App>, Path(key): Path<String>) -> Result<impl IntoResponse> {
    Ok(Json(app.order_view(&key).await?))
}
async fn order_qr(
    State(app): State<App>,
    Path((key, position)): Path<(String, i16)>,
) -> Result<impl IntoResponse> {
    Ok((
        [(header::CONTENT_TYPE, "image/svg+xml")],
        app.order_qr(&key, position).await?,
    ))
}
async fn share(
    State(app): State<App>,
    Path((key, position)): Path<(String, i16)>,
    Json(input): Json<ShareRequest>,
) -> Result<impl IntoResponse> {
    Ok(Json(app.share(&key, position, input).await?))
}
async fn shared(State(app): State<App>, Path(key): Path<String>) -> Result<impl IntoResponse> {
    Ok(Json(app.shared_view(&key).await?))
}
async fn shared_qr(State(app): State<App>, Path(key): Path<String>) -> Result<impl IntoResponse> {
    Ok((
        [(header::CONTENT_TYPE, "image/svg+xml")],
        app.shared_qr(&key).await?,
    ))
}
async fn staff_page() -> Result<Html<String>> {
    Ok(Html(
        tokio::fs::read_to_string("web/dist/staff.html")
            .await
            .map_err(Fault::internal)?,
    ))
}
async fn dashboard(State(app): State<App>) -> Result<impl IntoResponse> {
    Ok(Json(app.dashboard().await?))
}
async fn staff_seats(State(app): State<App>) -> Result<impl IntoResponse> {
    Ok(Json(app.staff_seats().await?))
}
async fn change_seat(
    State(app): State<App>,
    axum::Extension(actor): axum::Extension<Actor>,
    Path(id): Path<String>,
    Json(input): Json<SeatChange>,
) -> Result<StatusCode> {
    app.change_seat(&actor.0, &id, input).await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn schedule(
    State(app): State<App>,
    axum::Extension(actor): axum::Extension<Actor>,
    Json(input): Json<Schedule>,
) -> Result<StatusCode> {
    app.schedule(&actor.0, input).await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn preview(State(app): State<App>) -> Result<impl IntoResponse> {
    Ok(Json(app.preview().await?))
}
async fn approve(
    State(app): State<App>,
    axum::Extension(actor): axum::Extension<Actor>,
    Json(input): Json<Approval>,
) -> Result<StatusCode> {
    app.approve_publication(&actor.0, input).await?;
    Ok(StatusCode::NO_CONTENT)
}
#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    q: String,
}

async fn staff_orders(
    State(app): State<App>,
    Json(search): Json<Search>,
) -> Result<impl IntoResponse> {
    Ok(Json(app.staff_orders(&search.q).await?))
}
async fn move_seats(
    State(app): State<App>,
    axum::Extension(actor): axum::Extension<Actor>,
    Path(id): Path<i64>,
    Json(input): Json<MoveSeats>,
) -> Result<StatusCode> {
    app.move_seats(&actor.0, id, input).await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn manual_check_in(
    State(app): State<App>,
    axum::Extension(actor): axum::Extension<Actor>,
    Path((id, position)): Path<(i64, i16)>,
    Json(_): Json<serde_json::Value>,
) -> Result<impl IntoResponse> {
    Ok(Json(app.manual_check_in(&actor.0, id, position).await?))
}

#[derive(Deserialize)]
struct ScanCode {
    code: String,
}

async fn scan(
    State(app): State<App>,
    axum::Extension(actor): axum::Extension<Actor>,
    Json(input): Json<ScanCode>,
) -> Result<impl IntoResponse> {
    Ok(Json(app.scan(&actor.0, &input.code).await?))
}
async fn scan_photo(
    State(app): State<App>,
    axum::Extension(actor): axum::Extension<Actor>,
    headers: HeaderMap,
    photo: Bytes,
) -> Result<impl IntoResponse> {
    let image = headers
        .get(header::CONTENT_TYPE)
        .and_then(|header| header.to_str().ok())
        .is_some_and(|value| value.starts_with("image/"));
    if !image {
        return Err(Fault::invalid("QRコードを撮影した画像を選んでください。"));
    }
    Ok(Json(app.scan_from_photo(&actor.0, photo.to_vec()).await?))
}
async fn demo_mail(State(app): State<App>) -> Result<impl IntoResponse> {
    Ok(Json(app.demo_mail().await?))
}
async fn demo_attachment(State(app): State<App>, Path(id): Path<i64>) -> Result<impl IntoResponse> {
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"tickets.pdf\"",
            ),
        ],
        app.demo_attachment(id).await?,
    ))
}
