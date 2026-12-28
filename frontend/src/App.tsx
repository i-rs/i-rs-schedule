import { BrowserRouter, Routes, Route, useLocation } from "react-router-dom";
import { lazy, Suspense, useEffect, useState } from "react";
const Dashboard = lazy(() => import("@/pages/Dashboard"));
const Tasks = lazy(() => import("@/pages/Tasks"));
const Executions = lazy(() => import("@/pages/Executions"));
import { t, useLang } from "@/lib/i18n";
import { ErrorBoundary } from "@/components/ErrorBoundary";
import { AuthDialog } from "@/components/AuthDialog";
import { SettingsDialog } from "@/components/SettingsDialog";
import { MaintenanceBanner } from "@/components/MaintenanceBanner";
import { AppSidebar } from "@/components/app-sidebar";
import { SiteHeader } from "@/components/site-header";
import { getHealth, type HealthStatus } from "@/api";
import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar";
import { Skeleton } from "@/components/ui/skeleton";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";

const pageTitles: Record<string, string> = {
  "/": "Dashboard",
  "/tasks": "Tasks",
  "/executions": "Executions",
};

/** 按路由更新浏览器标签页标题。 */
function DocumentTitle() {
  const { pathname } = useLocation();
  const lang = useLang();
  useEffect(() => {
    const name = pageTitles[pathname];
    document.title = `${name ? t(name) : "i-rs-schedule"} · i-rs-schedule`;
  }, [pathname, lang]);
  return null;
}

function App() {
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [health, setHealth] = useState<HealthStatus | null>(null);

  useEffect(() => {
    let alive = true;
    getHealth()
      .then((h) => {
        if (alive) setHealth(h);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  return (
    <TooltipProvider>
      <AuthDialog />
      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />
      <Toaster />
      <BrowserRouter>
        <DocumentTitle />
        <SidebarProvider defaultOpen>
          <AppSidebar health={health} onOpenSettings={() => setSettingsOpen(true)} />
          <SidebarInset>
            <SiteHeader />
            <MaintenanceBanner />
            <div className="@container/main flex flex-1 flex-col gap-4 p-4 pt-0">
              <ErrorBoundary>
                <Suspense
                  fallback={
                    <div className="flex flex-col gap-4">
                      <Skeleton className="h-8 w-48" />
                      <Skeleton className="h-64 w-full" />
                    </div>
                  }
                >
                  <Routes>
                    <Route path="/" element={<Dashboard />} />
                    <Route path="/tasks" element={<Tasks />} />
                    <Route path="/executions" element={<Executions />} />
                  </Routes>
                </Suspense>
              </ErrorBoundary>
            </div>
          </SidebarInset>
        </SidebarProvider>
      </BrowserRouter>
    </TooltipProvider>
  );
}

export default App;
