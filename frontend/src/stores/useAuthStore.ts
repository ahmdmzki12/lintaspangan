import { create } from "zustand";

export interface AuthUser {
  id: string;
  email: string;
  name: string;
  role: string;
  tenant_id?: string;
  tenant_code?: string;
  tenant_name?: string;
}

interface StoredAuth {
  token: string | null;
  user: AuthUser | null;
  rememberMe: boolean;
}

const STORAGE_KEY = "lintaspangan-auth";
const LEGACY_KEY = "untungsampai-auth";

function readInitialAuth(): StoredAuth {
  if (typeof window === "undefined") {
    return { token: null, user: null, rememberMe: true };
  }
  try {
    const rawSession = window.sessionStorage.getItem(STORAGE_KEY);
    if (rawSession) {
      const parsed = JSON.parse(rawSession);
      const state = parsed?.state ?? parsed;
      if (state?.token) {
        return { token: state.token, user: state.user ?? null, rememberMe: false };
      }
    }
    const rawLocal =
      window.localStorage.getItem(STORAGE_KEY) ?? window.localStorage.getItem(LEGACY_KEY);
    if (rawLocal) {
      const parsed = JSON.parse(rawLocal);
      const state = parsed?.state ?? parsed;
      if (state?.token) {
        return { token: state.token, user: state.user ?? null, rememberMe: true };
      }
    }
  } catch {
    /* corrupt storage */
  }
  return { token: null, user: null, rememberMe: true };
}

function writeStoredAuth(token: string | null, user: AuthUser | null, rememberMe: boolean) {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.removeItem(LEGACY_KEY);
    if (!token || !user) {
      window.localStorage.removeItem(STORAGE_KEY);
      window.sessionStorage.removeItem(STORAGE_KEY);
      return;
    }
    const payload = JSON.stringify({ state: { token, user }, version: 1 });
    if (rememberMe) {
      window.localStorage.setItem(STORAGE_KEY, payload);
      window.sessionStorage.removeItem(STORAGE_KEY);
    } else {
      window.sessionStorage.setItem(STORAGE_KEY, payload);
      window.localStorage.removeItem(STORAGE_KEY);
    }
  } catch {
    /* storage unavailable */
  }
}

interface AuthState {
  token: string | null;
  user: AuthUser | null;
  rememberMe: boolean;
  setSession: (token: string, user: AuthUser, rememberMe?: boolean) => void;
  updateUser: (user: AuthUser) => void;
  clear: () => void;
}

const initial = readInitialAuth();

export const useAuthStore = create<AuthState>()((set, get) => ({
  token: initial.token,
  user: initial.user,
  rememberMe: initial.rememberMe,
  setSession: (token, user, rememberMe = get().rememberMe) => {
    writeStoredAuth(token, user, rememberMe);
    set({ token, user, rememberMe });
  },
  updateUser: (user) => {
    const { token, rememberMe } = get();
    writeStoredAuth(token, user, rememberMe);
    set({ user });
  },
  clear: () => {
    writeStoredAuth(null, null, true);
    set({ token: null, user: null });
  },
}));

/** Read the current token outside React (API client, SSE). */
export function authToken(): string | null {
  return useAuthStore.getState().token;
}
