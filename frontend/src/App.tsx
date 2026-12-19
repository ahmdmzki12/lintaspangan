import { useEffect, type ReactNode } from "react";
import { Navigate, Route, Routes } from "react-router-dom";
import { meRequest } from "./api/client";
import BackdropScene from "./components/spatial/BackdropScene";
import { SpatialChromeProvider } from "./components/spatial/SpatialChrome";
import Allocation from "./pages/Allocation";
import Dashboard from "./pages/Dashboard";
import Departure from "./pages/Departure";
import Invoice from "./pages/Invoice";
import Landing from "./pages/Landing";
import Login from "./pages/Login";
import Register from "./pages/Register";
import WeatherWatch from "./pages/WeatherWatch";
import { useAuthStore } from "./stores/useAuthStore";

function RequireAuth({ children }: { children: ReactNode }) {
  const token = useAuthStore((s) => s.token);
  if (!token) return <Navigate to="/login" replace />;
  return <>{children}</>;
}

export default function App() {
  const token = useAuthStore((s) => s.token);
  const updateUser = useAuthStore((s) => s.updateUser);

  useEffect(() => {
    if (!token) return;
    let cancelled = false;
    meRequest()
      .then((user) => {
        if (!cancelled) updateUser(user);
      })
      .catch(() => {
        /* 401 clears auth store via client.ts; transient network error keeps local session */
      });
    return () => {
      cancelled = true;
    };
  }, [token, updateUser]);

  return (
    <SpatialChromeProvider>
      <BackdropScene />
      <Routes>
        <Route path="/" element={<Landing />} />
        <Route
          path="/login"
          element={token ? <Navigate to="/dashboard" replace /> : <Login />}
        />
        <Route
          path="/register"
          element={token ? <Navigate to="/dashboard" replace /> : <Register />}
        />
        <Route
          path="/dashboard"
          element={
            <RequireAuth>
              <Dashboard />
            </RequireAuth>
          }
        />
        <Route
          path="/cuaca"
          element={
            <RequireAuth>
              <WeatherWatch />
            </RequireAuth>
          }
        />
        <Route
          path="/keberangkatan"
          element={
            <RequireAuth>
              <Departure />
            </RequireAuth>
          }
        />
        <Route
          path="/alokasi"
          element={
            <RequireAuth>
              <Allocation />
            </RequireAuth>
          }
        />
        <Route
          path="/invoice"
          element={
            <RequireAuth>
              <Invoice />
            </RequireAuth>
          }
        />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
    </SpatialChromeProvider>
  );
}
