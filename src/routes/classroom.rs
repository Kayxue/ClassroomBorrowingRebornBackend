use axum::{
    Json, Router,
    body::Bytes,
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use axum_login::permission_required;
use axum_typed_multipart::{TryFromMultipart, TypedMultipart};
use nanoid::nanoid;
use sea_orm::{
    ActiveValue::{NotSet, Set},
    DerivePartialModel, EntityTrait,
    TryInsertResult::{Conflicted, Inserted},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{
    AppState,
    entities::{classroom, prelude::Classroom, sea_orm_active_enums::Roles},
    login_system::AuthBackend,
};

#[derive(TryFromMultipart)]
struct CreateClassroomBody {
    name: String,
    place: String,
    description: String,
    #[form_data(limit = "1MB")]
    pictures: Vec<Bytes>,
}

#[derive(DerivePartialModel, Serialize, Deserialize)]
#[sea_orm(entity = "classroom::Entity")]
struct ClassroomListResponse {
    pub id: String,
    pub name: String,
    pub description: String,
    pub pictures: Option<Vec<Vec<u8>>>,
}

async fn create_classroom(
    State(state): State<AppState>,
    TypedMultipart(body): TypedMultipart<CreateClassroomBody>,
) -> impl IntoResponse {
    let CreateClassroomBody {
        name,
        place,
        description,
        pictures,
    } = body;

    let current_time = OffsetDateTime::now_local().unwrap();

    let new_classroom = classroom::ActiveModel {
        id: Set(nanoid!()),
        name: Set(name),
        place: Set(place),
        description: Set(description),
        added_time: Set(current_time),
        updated_time: Set(current_time),
        pictures: if pictures.len() <= 0 {
            NotSet
        } else {
            Set(Some(pictures.into_iter().map(|e| e.to_vec()).collect()))
        },
    };

    match Classroom::insert(new_classroom)
        .on_conflict_do_nothing_on([classroom::Column::Name])
        .exec_with_returning(&state.db)
        .await
    {
        Ok(Inserted(classroom)) => (StatusCode::CREATED, Json(classroom)).into_response(),
        Ok(Conflicted) => (
            StatusCode::BAD_REQUEST,
            "Classroom name is conflicted with other classroom",
        )
            .into_response(),
        _ => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Server error: Failed to create classroom",
        )
            .into_response(),
    }
}

async fn get_classrooms(State(state): State<AppState>) -> impl IntoResponse {
    match Classroom::find()
        .into_partial_model::<ClassroomListResponse>()
        .all(&state.db)
        .await
    {
        Ok(classrooms) => (StatusCode::OK, Json(classrooms)).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to fetch classrooms",
        )
            .into_response(),
    }
}

pub fn classroom_router() -> Router<AppState> {
    let admin_only_route = Router::new()
        .route("/create", post(create_classroom))
        .route_layer(permission_required!(AuthBackend, Roles::Admin));

    Router::new()
        .route("/get_classrooms", get(get_classrooms))
        .merge(admin_only_route)
}
