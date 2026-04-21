use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::mysql::MySqlPool;
use std::net::SocketAddr;
use dotenvy::dotenv;
use std::env;
use tokio::fs;
use tower_http::cors::CorsLayer;

#[derive(Serialize, Deserialize, sqlx::FromRow)]
struct Category {
    id: i64,
    name: String,
    description: Option<String>,
}

#[derive(Deserialize)]
struct CreateCategory {
    name: String,
    description: Option<String>,
}

#[derive(Deserialize)]
struct UpdateCategory {
    name: Option<String>,
    description: Option<String>,
}

#[derive(Serialize, Deserialize, sqlx::FromRow)]
struct Product {
    id: i64,
    name: String,
    description: Option<String>,
    price: f64,
    category_id: Option<i64>,
}

#[derive(Deserialize)]
struct CreateProduct {
    name: String,
    description: Option<String>,
    price: f64,
    category_id: Option<i64>,
}

#[derive(Deserialize)]
struct UpdateProduct {
    name: Option<String>,
    description: Option<String>,
    price: Option<f64>,
    category_id: Option<i64>,
}

#[tokio::main]
async fn main() {
    dotenv().ok();
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let pool = MySqlPool::connect(&database_url)
        .await
        .expect("Failed to create pool");

    let app = Router::new()
        .route("/favicon.ico", get(|| async { StatusCode::NO_CONTENT }))
        .route("/static/{*path}", get(static_handler))
        .route("/", get(root_handler))
        .route("/categories", get(get_categories).post(create_category))
        .route(
            "/categories/{id}",
            get(get_category).put(update_category).delete(delete_category),
        )
        .route("/products", get(get_products).post(create_product))
        .route(
            "/products/{id}",
            get(get_product).put(update_product).delete(delete_product),
        )
        .layer(CorsLayer::permissive())
        .with_state(pool);

    async fn root_handler() -> impl IntoResponse {
        (StatusCode::PERMANENT_REDIRECT, [("Location", "/static/index.html")]).into_response()
    }

    async fn static_handler(Path(path): Path<String>) -> impl IntoResponse {
        let path = path.trim_start_matches('/');
        let file_path = format!("static/{}", path);
        match fs::read(&file_path).await {
            Ok(content) => {
                let mime = if path.ends_with(".html") {
                    "text/html"
                } else if path.ends_with(".css") {
                    "text/css"
                } else if path.ends_with(".js") {
                    "application/javascript"
                } else {
                    "application/octet-stream"
                };
                ([(axum::http::header::CONTENT_TYPE, mime)], content).into_response()
            }
            Err(_) => StatusCode::NOT_FOUND.into_response(),
        }
    }

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn get_categories(State(pool): State<MySqlPool>) -> impl IntoResponse {
    let categories = sqlx::query_as::<_, Category>("SELECT * FROM categories")
        .fetch_all(&pool)
        .await;

    match categories {
        Ok(categories) => (StatusCode::OK, Json(categories)).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn get_category(
    State(pool): State<MySqlPool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let category = sqlx::query_as::<_, Category>("SELECT * FROM categories WHERE id = ?")
        .bind(id)
        .fetch_one(&pool)
        .await;

    match category {
        Ok(category) => (StatusCode::OK, Json(category)).into_response(),
        Err(sqlx::Error::RowNotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn create_category(
    State(pool): State<MySqlPool>,
    Json(payload): Json<CreateCategory>,
) -> impl IntoResponse {
    let result = sqlx::query(
        "INSERT INTO categories (name, description) VALUES (?, ?)"
    )
    .bind(payload.name)
    .bind(payload.description)
    .execute(&pool)
    .await;
    
    match result {
        Ok(res) => {
            let id = res.last_insert_id() as i64;
            let category = sqlx::query_as::<_, Category>("SELECT * FROM categories WHERE id = ?")
                .bind(id)
                .fetch_one(&pool)
                .await;

            match category {
                Ok(category) => (StatusCode::CREATED, Json(category)).into_response(),
                Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
            }
        },
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn update_category(
    State(pool): State<MySqlPool>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateCategory>,
) -> impl IntoResponse {
    let mut tx = pool.begin().await.unwrap();

    let category = sqlx::query_as::<_, Category>("SELECT * FROM categories WHERE id = ? FOR UPDATE")
        .bind(id)
        .fetch_one(&mut *tx)
        .await;

    if category.is_err() {
        return StatusCode::NOT_FOUND.into_response();
    }

    let category = category.unwrap();

    let name = payload.name.unwrap_or(category.name);
    let description = payload.description.or(category.description);

    let result = sqlx::query(
        "UPDATE categories SET name = ?, description = ? WHERE id = ?"
    )
    .bind(&name)
    .bind(&description)
    .bind(id)
    .execute(&mut *tx)
    .await;

    match result {
        Ok(_) => {
            tx.commit().await.unwrap();
            let updated_category = Category {
                id,
                name,
                description,
            };
            (StatusCode::OK, Json(updated_category)).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn delete_category(
    State(pool): State<MySqlPool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let result = sqlx::query("DELETE FROM categories WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await;

    match result {
        Ok(res) if res.rows_affected() == 0 => StatusCode::NOT_FOUND.into_response(),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn get_products(State(pool): State<MySqlPool>) -> impl IntoResponse {
    let products = sqlx::query_as::<_, Product>("SELECT * FROM products")
        .fetch_all(&pool)
        .await;

    match products {
        Ok(products) => (StatusCode::OK, Json(products)).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn get_product(
    State(pool): State<MySqlPool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let product = sqlx::query_as::<_, Product>("SELECT * FROM products WHERE id = ?")
        .bind(id)
        .fetch_one(&pool)
        .await;

    match product {
        Ok(product) => (StatusCode::OK, Json(product)).into_response(),
        Err(sqlx::Error::RowNotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn create_product(
    State(pool): State<MySqlPool>,
    Json(payload): Json<CreateProduct>,
) -> impl IntoResponse {
    let result = sqlx::query(
        "INSERT INTO products (name, description, price, category_id) VALUES (?, ?, ?, ?)"
    )
    .bind(payload.name)
    .bind(payload.description)
    .bind(payload.price)
    .bind(payload.category_id)
    .execute(&pool)
    .await;
    
 
    match result {
        Ok(res) => {

            let id = res.last_insert_id() as i64;
            let product = sqlx::query_as::<_, Product>("SELECT * FROM products WHERE id = ?")
                .bind(id)
                .fetch_one(&pool)
                .await;

            match product {
                Ok(product) => (StatusCode::CREATED, Json(product)).into_response(),
                Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
            }

        },
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn update_product(
    State(pool): State<MySqlPool>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateProduct>,
) -> impl IntoResponse {
    let mut tx = pool.begin().await.unwrap();

    let product = sqlx::query_as::<_, Product>("SELECT * FROM products WHERE id = ? FOR UPDATE")
        .bind(id)
        .fetch_one(&mut *tx)
        .await;

    if product.is_err() {
        return StatusCode::NOT_FOUND.into_response();
    }

    let product = product.unwrap();

    let name = payload.name.unwrap_or(product.name);
    let description = payload.description.or(product.description);
    let price = payload.price.unwrap_or(product.price);
    let category_id = payload.category_id.or(product.category_id);

    let result = sqlx::query(
        "UPDATE products SET name = ?, description = ?, price = ?, category_id = ? WHERE id = ?"
    )
    .bind(&name)
    .bind(&description)
    .bind(price)
    .bind(category_id)
    .bind(id)
    .execute(&mut *tx)
    .await;

    match result {
        Ok(_) => {
            tx.commit().await.unwrap();
            let updated_product = Product {
                id,
                name,
                description,
                price,
                category_id,
            };
            (StatusCode::OK, Json(updated_product)).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn delete_product(
    State(pool): State<MySqlPool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let result = sqlx::query("DELETE FROM products WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await;

    match result {
        Ok(res) if res.rows_affected() == 0 => StatusCode::NOT_FOUND.into_response(),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}
