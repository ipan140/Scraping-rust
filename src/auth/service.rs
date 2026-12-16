use crate::auth::model::{
    AuthResponse, Claims, LoginRequest, RegisterRequest, UpdateProfileRequest, User, UserResponse,
};
use crate::auth::repository;
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use sqlx::PgPool;
use uuid::Uuid;

pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let parsed = match PasswordHash::new(hash) {
        Ok(h) => h,
        Err(_) => return false,
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn create_jwt(user: &User, secret: &str) -> Result<String, String> {
    let exp = (Utc::now() + Duration::hours(24)).timestamp() as usize;
    let claims = Claims {
        sub: user.id.clone(),
        email: user.email.clone(),
        role: user.role.clone(),
        exp,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| e.to_string())
}

pub fn verify_jwt(token: &str, secret: &str) -> Result<Claims, String> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|e| e.to_string())
}

pub async fn register(
    pool: &PgPool,
    jwt_secret: &str,
    req: RegisterRequest,
) -> Result<AuthResponse, (u16, String)> {
    if req.email.trim().is_empty() || req.password.len() < 6 {
        return Err((400, "Email valid dan password minimal 6 karakter".into()));
    }

    if let Ok(Some(_)) = repository::find_by_email(pool, &req.email).await {
        return Err((409, "Email sudah terdaftar".into()));
    }

    let password_hash = hash_password(&req.password).map_err(|e| (500, e))?;
    let user = User {
        id: Uuid::new_v4().to_string(),
        email: req.email,
        name: req.name,
        password_hash,
        role: "user".to_string(),
        created_at: Utc::now().to_rfc3339(),
    };

    repository::create_user(pool, &user)
        .await
        .map_err(|e| (500, e.to_string()))?;

    let token = create_jwt(&user, jwt_secret).map_err(|e| (500, e))?;
    Ok(AuthResponse {
        token,
        user: UserResponse::from(user),
    })
}

pub async fn update_profile(
    pool: &PgPool,
    user_id: &str,
    req: UpdateProfileRequest,
) -> Result<UserResponse, (u16, String)> {
    let mut user = repository::find_by_id(pool, user_id)
        .await
        .map_err(|e| (500, e.to_string()))?
        .ok_or((404, "User tidak ditemukan".to_string()))?;

    if let Some(name) = req.name {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err((400, "Nama tidak boleh kosong".to_string()));
        }
        user.name = trimmed;
    }

    if let Some(password) = req.password {
        if password.len() < 6 {
            return Err((400, "Password minimal 6 karakter".to_string()));
        }
        user.password_hash = hash_password(&password).map_err(|e| (500, e))?;
    }

    repository::update_user(pool, &user.id, &user.name, &user.password_hash)
        .await
        .map_err(|e| (500, e.to_string()))?;

    Ok(UserResponse::from(user))
}

pub async fn login(
    pool: &PgPool,
    jwt_secret: &str,
    req: LoginRequest,
) -> Result<AuthResponse, (u16, String)> {
    let user = repository::find_by_email(pool, &req.email)
        .await
        .map_err(|e| (500, e.to_string()))?
        .ok_or((401, "Email atau password salah".to_string()))?;

    if !verify_password(&req.password, &user.password_hash) {
        return Err((401, "Email atau password salah".to_string()));
    }

    let token = create_jwt(&user, jwt_secret).map_err(|e| (500, e))?;
    Ok(AuthResponse {
        token,
        user: UserResponse::from(user),
    })
}

pub async fn update_profile(
    pool: &PgPool,
    user_id: &str,
    req: UpdateProfileRequest,
) -> Result<UserResponse, (u16, String)> {
    let mut user = repository::find_by_id(pool, user_id)
        .await
        .map_err(|e| (500, e.to_string()))?
        .ok_or((404, "User tidak ditemukan".to_string()))?;

    if let Some(name) = req.name {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err((400, "Nama tidak boleh kosong".to_string()));
        }
        user.name = trimmed;
    }

    if let Some(password) = req.password {
        if password.len() < 6 {
            return Err((400, "Password minimal 6 karakter".to_string()));
        }
        user.password_hash = hash_password(&password).map_err(|e| (500, e))?;
    }

    repository::update_user(pool, &user.id, &user.name, &user.password_hash)
        .await
        .map_err(|e| (500, e.to_string()))?;

    Ok(UserResponse::from(user))
}
