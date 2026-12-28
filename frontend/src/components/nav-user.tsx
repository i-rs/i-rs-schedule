import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  useSidebar,
} from "@/components/ui/sidebar";
import { getToken, setToken } from "@/api";
import { toast } from "@/hooks/useToast";
import { useTheme } from "@/hooks/useTheme";
import { t, toggleLang, useLang } from "@/lib/i18n";
import { ChevronsUpDown, Languages, LogOut, Moon, Settings2, Sun } from "lucide-react";

export type NavUserInfo = {
  name: string;
  email: string;
  initials: string;
  avatar?: string;
};

export function NavUser({
  user,
  onOpenSettings,
}: {
  user: NavUserInfo;
  onOpenSettings: () => void;
}) {
  const { isMobile } = useSidebar();
  const { theme, toggle } = useTheme();
  const lang = useLang();
  const hasToken = Boolean(getToken());
  void lang;

  const signOut = () => {
    setToken("");
    toast.success(t("Signed out"));
    window.location.reload();
  };

  return (
    <SidebarMenu>
      <SidebarMenuItem>
        <DropdownMenu>
          <DropdownMenuTrigger
            render={<SidebarMenuButton size="lg" className="aria-expanded:bg-muted" />}
          >
            <Avatar>
              <AvatarImage src={user.avatar} alt={user.name} />
              <AvatarFallback>{user.initials}</AvatarFallback>
            </Avatar>
            <div className="grid flex-1 text-left text-sm leading-tight">
              <span className="truncate font-medium">{t(user.name)}</span>
              <span className="truncate text-xs">{user.email}</span>
            </div>
            <ChevronsUpDown className="ml-auto size-4" />
          </DropdownMenuTrigger>
          <DropdownMenuContent
            className="w-fit"
            side={isMobile ? "bottom" : "right"}
            align="end"
            sideOffset={4}
          >
            <DropdownMenuGroup>
              <DropdownMenuLabel className="p-0 font-normal">
                <div className="flex items-center gap-2 px-1 py-1.5 text-left text-sm">
                  <Avatar>
                    <AvatarImage src={user.avatar} alt={user.name} />
                    <AvatarFallback>{user.initials}</AvatarFallback>
                  </Avatar>
                  <div className="grid flex-1 text-left text-sm leading-tight">
                    <span className="truncate font-medium">{t(user.name)}</span>
                    <span className="truncate text-xs">{user.email}</span>
                  </div>
                </div>
              </DropdownMenuLabel>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
              <DropdownMenuItem onClick={onOpenSettings}>
                <Settings2 />
                {t("Settings")}
              </DropdownMenuItem>
              <DropdownMenuItem onClick={toggleLang}>
                <Languages />
                {t("Language")}
                <DropdownMenuShortcut>{lang === "zh" ? "中文" : "EN"}</DropdownMenuShortcut>
              </DropdownMenuItem>
              <DropdownMenuItem onClick={toggle}>
                {theme === "dark" ? <Sun /> : <Moon />}
                {theme === "dark" ? t("Light mode") : t("Dark mode")}
              </DropdownMenuItem>
            </DropdownMenuGroup>
            {hasToken && (
              <>
                <DropdownMenuSeparator />
                <DropdownMenuGroup>
                  <DropdownMenuItem variant="destructive" onClick={signOut}>
                    <LogOut />
                    {t("Sign out")}
                  </DropdownMenuItem>
                </DropdownMenuGroup>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  );
}
