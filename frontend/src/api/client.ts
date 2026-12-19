import { authToken, useAuthStore } from "../stores/useAuthStore";
import type { AuthUser } from "../stores/useAuthStore";

export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
    message: string
  ) {
    super(message);
  }
}

export interface AuthSession {
  token: string;
  user: AuthUser;
}

export interface TenantMember {
  id: string;
  email: string;
  name: string;
  role: string;
  created_at: string;
}

export interface TenantInfo {
  id: string;
  code: string;
  name: string;
  max_members: number;
  member_count: number;
  members: TenantMember[];
}

export function loginRequest(
  email: string,
  password: string,
  rememberMe = true
): Promise<AuthSession> {
  return postJson<AuthSession>("/api/auth/login", {
    email,
    password,
    remember_me: rememberMe,
  });
}

export function registerRequest(
  email: string,
  name: string,
  password: string,
  tenantCode?: string,
  tenantName?: string
): Promise<AuthSession> {
  return postJson<AuthSession>("/api/auth/register", {
    email,
    name,
    password,
    tenant_code: tenantCode?.trim() ? tenantCode.trim().toUpperCase() : undefined,
    tenant_name: tenantName?.trim() ? tenantName.trim() : undefined,
  });
}

export function meRequest(): Promise<AuthUser> {
  return getJson<AuthUser>("/api/auth/me");
}

export function tenantInfoRequest(): Promise<TenantInfo> {
  return getJson<TenantInfo>("/api/auth/tenant");
}

export async function logoutRequest(): Promise<void> {
  try {
    await postJson<{ ok: boolean }>("/api/auth/logout");
  } catch {
    /* ignore network/expired errors on logout */
  }
}

export async function getJson<T>(path: string): Promise<T> {
  return requestJson<T>(path, { method: "GET" });
}

export async function postJson<T>(path: string, body?: unknown): Promise<T> {
  return requestJson<T>(path, {
    method: "POST",
    headers: body === undefined ? undefined : { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
}

async function requestJson<T>(path: string, init: RequestInit): Promise<T> {
  const token = authToken();
  const headers: Record<string, string> = {
    Accept: "application/json",
    ...((init.headers as Record<string, string> | undefined) ?? {}),
  };
  if (token) headers.Authorization = `Bearer ${token}`;

  const res = await fetch(path, { ...init, headers });
  if (res.status === 401) {
    useAuthStore.getState().clear();
  }
  if (!res.ok) {
    let code = "HTTP_ERROR";
    let message = `Permintaan gagal (${res.status})`;
    try {
      const body = await res.json();
      code = body?.error?.code ?? code;
      message = body?.error?.message ?? message;
    } catch {
      /* non-JSON error body */
    }
    throw new ApiError(res.status, code, message);
  }
  return res.json() as Promise<T>;
}
