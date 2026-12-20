import { BrowserRouter, Routes, Route, NavLink, useLocation } from "react-router-dom";
import { lazy, Suspense, useEffect, useState, type CSSProperties } from "react";
const Dashboard = lazy(() => import("@/pages/Dashboard"));
const Tasks = lazy(() => import("@/pages/Tasks"));
const Executions = lazy(() => import("@/pages/Executions"));
import {
  LayoutDashboard,
  ListTodo,
  ScrollText,
  Sun,
  Moon,
  Languages,
  Settings2,
} from "lucide-react";
import { useTheme } from "@/hooks/useTheme";
import { t, toggleLang, useLang } from "@/lib/i18n";
import { ErrorBoundary } from "@/components/ErrorBoundary";
import { AuthDialog } from "@/components/AuthDialog";
import { SettingsDialog } from "@/components/SettingsDialog";
import { MaintenanceBanner } from "@/components/MaintenanceBanner";
import { getHealth, type HealthStatus } from "@/api";
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarInset,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarProvider,
  SidebarRail,
  SidebarTrigger,
  useSidebar,
} from "@/components/ui/sidebar";
import { Button } from "@/components/ui/button";
import { Separator } from "@/components/ui/separator";
import { Skeleton } from "@/components/ui/skeleton";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";

const nav = [
  { to: "/", label: "Dashboard", icon: LayoutDashboard },
  { to: "/tasks", label: "Tasks", icon: ListTodo },
  { to: "/executions", label: "Executions", icon: ScrollText },
];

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

/** dashboard-01 模板风格:inset Sidebar + SidebarInset。 */
function AppSidebar({
  onOpenSettings,
  health,
}: {
  onOpenSettings: () => void;
  health: HealthStatus | null;
}) {
  const { pathname } = useLocation();
  const { setOpenMobile } = useSidebar();
  const lang = useLang();
  void lang;

  const handleClick = () => setOpenMobile(false);

  return (
    <Sidebar variant="inset" collapsible="icon">
      <SidebarHeader>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton
              size="lg"
              tooltip="i-rs-schedule"
              render={<NavLink to="/" onClick={handleClick} />}
            >
              <div className="flex aspect-square size-8 items-center justify-center rounded-lg bg-primary text-xs font-bold text-primary-foreground">
                S
              </div>
              <div className="grid flex-1 text-left text-sm leading-tight">
                <span className="truncate font-semibold">i-rs-schedule</span>
                <span className="truncate text-xs text-muted-foreground">
                  {t("Task scheduler")}
                </span>
              </div>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupLabel>{t("Navigation")}</SidebarGroupLabel>
          <SidebarGroupContent>
            <SidebarMenu>
              {nav.map(({ to, label, icon: Icon }) => {
                const active = pathname === to || (to !== "/" && pathname.startsWith(to));
                return (
                  <SidebarMenuItem key={to}>
                    <SidebarMenuButton
                      isActive={active}
                      tooltip={t(label)}
                      render={<NavLink to={to} end={to === "/"} onClick={handleClick} />}
                    >
                      <Icon />
                      <span>{t(label)}</span>
                    </SidebarMenuButton>
                  </SidebarMenuItem>
                );
              })}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
      <SidebarFooter>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton tooltip={t("Settings")} onClick={onOpenSettings}>
              <Settings2 />
              <span>{t("Settings")}</span>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
        <div className="flex items-center justify-between gap-2 px-2 pt-1 text-[11px] text-muted-foreground tabular-nums group-data-[collapsible=icon]:hidden">
          <span className="truncate">i-rs-schedule</span>
          <span className="shrink-0 rounded bg-sidebar-accent px-1.5 py-0.5">
            v{health?.version ?? "0.0.0"}
          </span>
        </div>
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
  );
}

function SiteHeader({ onOpenSettings }: { onOpenSettings: () => void }) {
  const { pathname } = useLocation();
  const { theme, toggle } = useTheme();
  const lang = useLang();
  void lang;

  return (
    <header className="flex h-(--header-height) shrink-0 items-center gap-2 border-b transition-[width,height] ease-linear group-has-data-[collapsible=icon]/sidebar-wrapper:h-(--header-height)">
      <div className="flex w-full items-center gap-1 px-4 lg:gap-2 lg:px-6">
        <SidebarTrigger className="-ml-1" />
        <Separator orientation="vertical" className="mx-2 h-4 data-vertical:self-auto" />
        <h1 className="text-base font-medium">{t(pageTitles[pathname] ?? "Dashboard")}</h1>
        <div className="ml-auto flex items-center gap-1">
          <Button size="icon-sm" variant="ghost" title="中文 / English" onClick={toggleLang}>
            <Languages />
          </Button>
          <Button size="icon-sm" variant="ghost" title={t("Settings")} onClick={onOpenSettings}>
            <Settings2 />
          </Button>
          <Button size="icon-sm" variant="ghost" onClick={toggle}>
            {theme === "dark" ? <Sun /> : <Moon />}
          </Button>
        </div>
      </div>
    </header>
  );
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
        <SidebarProvider
          defaultOpen
          style={
            {
              "--sidebar-width": "calc(var(--spacing) * 68)",
              "--header-height": "calc(var(--spacing) * 12)",
            } as CSSProperties
          }
        >
          <AppSidebar onOpenSettings={() => setSettingsOpen(true)} health={health} />
          <SidebarInset>
            <SiteHeader onOpenSettings={() => setSettingsOpen(true)} />
            <MaintenanceBanner />
            <div className="@container/main flex flex-1 flex-col gap-4 p-4 md:gap-6 md:p-6">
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
