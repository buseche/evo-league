//! Per-route permission guard: put `Perm<Marker>` as the FIRST extractor of a handler. It runs
//! before body extractors, so 401 (no session) and 403 (missing permission) win over any body or
//! path validation error.
use std::marker::PhantomData;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use super::context::AuthContext;
use super::permissions::Permission;
use crate::error::AppError;
use crate::state::AppState;

pub trait PermissionMarker: Send + Sync + 'static {
    const PERMISSION: Permission;
}

pub struct Perm<P: PermissionMarker> {
    pub auth: AuthContext,
    _marker: PhantomData<P>,
}

macro_rules! markers {
    ($($name:ident => $perm:ident),* $(,)?) => {$(
        pub struct $name;
        impl PermissionMarker for $name {
            const PERMISSION: Permission = Permission::$perm;
        }
    )*};
}

markers! {
    TournamentsManage => TournamentsManage,
    PatchesManage => PatchesManage,
    LobbiesManage => LobbiesManage,
    ServerRestart => ServerRestart,
    BrandingManage => BrandingManage,
    PlayersApprove => PlayersApprove,
    PlayersBan => PlayersBan,
    RolesManage => RolesManage,
    GuideManage => GuideManage,
}

impl<P: PermissionMarker> FromRequestParts<AppState> for Perm<P> {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth = AuthContext::from_request_parts(parts, state).await?;
        if !auth.has(P::PERMISSION) {
            return Err(AppError::Forbidden(format!(
                "missing permission {}",
                P::PERMISSION.as_str()
            )));
        }
        Ok(Self {
            auth,
            _marker: PhantomData,
        })
    }
}

/// Either of two permissions suffices (e.g. member listings serve approvers and ban officers).
pub struct PermAny<A: PermissionMarker, B: PermissionMarker> {
    pub auth: AuthContext,
    _marker: PhantomData<(A, B)>,
}

impl<A: PermissionMarker, B: PermissionMarker> FromRequestParts<AppState> for PermAny<A, B> {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth = AuthContext::from_request_parts(parts, state).await?;
        if !auth.has(A::PERMISSION) && !auth.has(B::PERMISSION) {
            return Err(AppError::Forbidden(format!(
                "missing permission {} or {}",
                A::PERMISSION.as_str(),
                B::PERMISSION.as_str()
            )));
        }
        Ok(Self {
            auth,
            _marker: PhantomData,
        })
    }
}
