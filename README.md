# Rust CRUD API

A RESTful CRUD API built with Rust, Axum, SQLx, and MySQL.

## Tech Stack

- **Axum** - Web framework
- **Tokio** - Async runtime
- **SQLx** - Async SQL driver
- **MySQL** - Database
- **Serde** - Serialization/deserialization
- **tower-http** - Middleware (CORS)
- **dotenvy** - Environment variable management

## Prerequisites

- Rust (latest stable)
- MySQL server

## Setup

1. Clone the repository:
```bash
git clone <repository-url>
cd rust_crud
```

2. Create a `.env` file in the root directory:
```env
DATABASE_URL=mysql://user:password@localhost:3306/database_name
```

3. Run the application:
```bash
cargo run
```

## Project Structure

```
rust_crud/
├── src/
│   └── main.rs
├── static/
├── Cargo.toml
├── .env
└── README.md
```


