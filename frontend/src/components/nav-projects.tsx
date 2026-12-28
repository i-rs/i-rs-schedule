import { Link, useNavigate } from "react-router-dom";
import { Copy, ExternalLink, MoreHorizontal } from "lucide-react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  SidebarGroup,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuAction,
  SidebarMenuButton,
  SidebarMenuItem,
  useSidebar,
} from "@/components/ui/sidebar";
import { toast } from "@/hooks/useToast";
import { t, useLang } from "@/lib/i18n";

export type NavProject = {
  name: string;
  url: string;
  icon: React.ReactNode;
};

export function NavProjects({ projects }: { projects: NavProject[] }) {
  const { isMobile, setOpenMobile } = useSidebar();
  const navigate = useNavigate();
  const lang = useLang();
  void lang;
  const closeMobile = () => setOpenMobile(false);

  const copyLink = async (url: string) => {
    try {
      await navigator.clipboard.writeText(`${window.location.origin}${url}`);
      toast.success(t("Link copied"));
    } catch {
      toast.error(t("Failed to copy"));
    }
  };

  return (
    <SidebarGroup className="group-data-[collapsible=icon]:hidden">
      <SidebarGroupLabel>{t("Quick views")}</SidebarGroupLabel>
      <SidebarMenu>
        {projects.map((item) => (
          <SidebarMenuItem key={item.name}>
            <SidebarMenuButton render={<Link to={item.url} onClick={closeMobile} />}>
              {item.icon}
              <span>{t(item.name)}</span>
            </SidebarMenuButton>
            <DropdownMenu>
              <DropdownMenuTrigger
                render={<SidebarMenuAction showOnHover className="aria-expanded:bg-muted" />}
              >
                <MoreHorizontal />
                <span className="sr-only">{t("More")}</span>
              </DropdownMenuTrigger>
              <DropdownMenuContent
                className="w-fit"
                side={isMobile ? "bottom" : "right"}
                align={isMobile ? "end" : "start"}
              >
                <DropdownMenuGroup>
                  <DropdownMenuItem
                    onClick={() => {
                      closeMobile();
                      navigate(item.url);
                    }}
                  >
                    <ExternalLink />
                    <span>{t("Open")}</span>
                  </DropdownMenuItem>
                  <DropdownMenuItem onClick={() => void copyLink(item.url)}>
                    <Copy />
                    <span>{t("Copy link")}</span>
                  </DropdownMenuItem>
                </DropdownMenuGroup>
              </DropdownMenuContent>
            </DropdownMenu>
          </SidebarMenuItem>
        ))}
        <SidebarMenuItem>
          <SidebarMenuButton
            className="text-sidebar-foreground/70"
            render={<Link to="/executions" onClick={closeMobile} />}
          >
            <MoreHorizontal className="text-sidebar-foreground/70" />
            <span>{t("All executions")}</span>
          </SidebarMenuButton>
        </SidebarMenuItem>
      </SidebarMenu>
    </SidebarGroup>
  );
}
