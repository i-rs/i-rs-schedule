import * as React from "react";
import { useLocation } from "react-router-dom";
import {
  Activity,
  CircleAlert,
  GalleryVerticalEnd,
  LayoutDashboard,
  ListTodo,
  PauseCircle,
  ScrollText,
} from "lucide-react";
import { NavMain, type NavMainItem } from "@/components/nav-main";
import { NavProjects, type NavProject } from "@/components/nav-projects";
import { NavUser } from "@/components/nav-user";
import { TeamSwitcher } from "@/components/team-switcher";
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarHeader,
  SidebarRail,
} from "@/components/ui/sidebar";
import type { HealthStatus } from "@/api";

export function AppSidebar({
  health,
  onOpenSettings,
  ...props
}: React.ComponentProps<typeof Sidebar> & {
  health: HealthStatus | null;
  onOpenSettings: () => void;
}) {
  const { pathname, search } = useLocation();
  const statusParam = new URLSearchParams(search).get("status");

  const version = health?.version ? `v${health.version}` : "self-hosted";
  const teams = [
    {
      name: "i-rs-schedule",
      logo: <GalleryVerticalEnd className="size-4" />,
      plan: version,
    },
  ];

  const execActive = pathname.startsWith("/executions");
  const navMain: NavMainItem[] = [
    {
      title: "Dashboard",
      url: "/",
      icon: <LayoutDashboard />,
      isActive: pathname === "/",
    },
    {
      title: "Tasks",
      url: "/tasks",
      icon: <ListTodo />,
      isActive: pathname.startsWith("/tasks"),
    },
    {
      title: "Executions",
      url: "/executions",
      icon: <ScrollText />,
      isActive: execActive,
      items: [
        {
          title: "All",
          url: "/executions",
          isActive: execActive && !statusParam,
        },
        {
          title: "Running",
          url: "/executions?status=running",
          isActive: execActive && statusParam === "running",
        },
        {
          title: "Success",
          url: "/executions?status=success",
          isActive: execActive && statusParam === "success",
        },
        {
          title: "Failure",
          url: "/executions?status=failure",
          isActive: execActive && statusParam === "failure",
        },
        {
          title: "Skipped",
          url: "/executions?status=skipped",
          isActive: execActive && statusParam === "skipped",
        },
      ],
    },
  ];

  const projects: NavProject[] = [
    {
      name: "Running now",
      url: "/executions?status=running",
      icon: <Activity />,
    },
    {
      name: "Failed runs",
      url: "/executions?status=failure",
      icon: <CircleAlert />,
    },
    {
      name: "Skipped runs",
      url: "/executions?status=skipped",
      icon: <PauseCircle />,
    },
  ];

  return (
    <Sidebar collapsible="icon" {...props}>
      <SidebarHeader>
        <TeamSwitcher teams={teams} onOpenSettings={onOpenSettings} />
      </SidebarHeader>
      <SidebarContent>
        <NavMain items={navMain} />
        <NavProjects projects={projects} />
      </SidebarContent>
      <SidebarFooter>
        <NavUser
          user={{
            name: "Administrator",
            email: health ? `v${health.version}` : "i-rs-schedule",
            initials: "IR",
          }}
          onOpenSettings={onOpenSettings}
        />
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
  );
}
