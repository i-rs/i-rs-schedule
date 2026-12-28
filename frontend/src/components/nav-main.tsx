import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { ChevronRight } from "lucide-react";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import {
  SidebarGroup,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSub,
  SidebarMenuSubButton,
  SidebarMenuSubItem,
  useSidebar,
} from "@/components/ui/sidebar";
import { t, useLang } from "@/lib/i18n";

export type NavMainItem = {
  title: string;
  url: string;
  icon?: React.ReactNode;
  isActive?: boolean;
  items?: {
    title: string;
    url: string;
    isActive?: boolean;
  }[];
};

type CollapsibleItem = NavMainItem & {
  items: NonNullable<NavMainItem["items"]>;
};

function CollapsibleNavItem({
  item,
  closeMobile,
}: {
  item: CollapsibleItem;
  closeMobile: () => void;
}) {
  const [open, setOpen] = useState(Boolean(item.isActive));
  useEffect(() => {
    if (item.isActive) setOpen(true);
  }, [item.isActive]);

  return (
    <Collapsible
      open={open}
      onOpenChange={setOpen}
      className="group/collapsible"
      render={<SidebarMenuItem />}
    >
      <CollapsibleTrigger
        render={<SidebarMenuButton tooltip={t(item.title)} isActive={item.isActive} />}
      >
        {item.icon}
        <span>{t(item.title)}</span>
        <ChevronRight className="ml-auto transition-transform duration-200 group-data-open/collapsible:rotate-90" />
      </CollapsibleTrigger>
      <CollapsibleContent>
        <SidebarMenuSub>
          {item.items.map((subItem) => (
            <SidebarMenuSubItem key={subItem.title}>
              <SidebarMenuSubButton
                isActive={subItem.isActive}
                render={<Link to={subItem.url} onClick={closeMobile} />}
              >
                <span>{t(subItem.title)}</span>
              </SidebarMenuSubButton>
            </SidebarMenuSubItem>
          ))}
        </SidebarMenuSub>
      </CollapsibleContent>
    </Collapsible>
  );
}

export function NavMain({ items }: { items: NavMainItem[] }) {
  const { setOpenMobile } = useSidebar();
  const lang = useLang();
  void lang;
  const closeMobile = () => setOpenMobile(false);

  return (
    <SidebarGroup>
      <SidebarGroupLabel>{t("Navigation")}</SidebarGroupLabel>
      <SidebarMenu>
        {items.map((item) => {
          const subItems = item.items;
          if (subItems?.length) {
            return (
              <CollapsibleNavItem
                key={item.title}
                item={{ ...item, items: subItems }}
                closeMobile={closeMobile}
              />
            );
          }
          return (
            <SidebarMenuItem key={item.title}>
              <SidebarMenuButton
                isActive={item.isActive}
                tooltip={t(item.title)}
                render={<Link to={item.url} onClick={closeMobile} />}
              >
                {item.icon}
                <span>{t(item.title)}</span>
              </SidebarMenuButton>
            </SidebarMenuItem>
          );
        })}
      </SidebarMenu>
    </SidebarGroup>
  );
}
