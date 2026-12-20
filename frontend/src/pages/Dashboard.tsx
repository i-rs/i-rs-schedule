import { useEffect } from "react";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Skeleton } from "@/components/ui/skeleton";
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  listTasks,
  listExecutions,
  dailyStats,
  getHealth,
  type Task,
  type TaskExecution,
  type DailyStat,
  type HealthStatus,
} from "@/api";
import { toast } from "@/hooks/useToast";
import { useApi } from "@/hooks/useApi";
import { useEvents } from "@/hooks/useEvents";
import { timeAgo, fullTime } from "@/lib/time";
import { t, statusText, useLang } from "@/lib/i18n";
import { ListTodo, Play, CheckCircle2, AlertCircle, Inbox } from "lucide-react";
import { Bar, BarChart, CartesianGrid, Line, XAxis, YAxis } from "recharts";
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from "@/components/ui/chart";

export default function Dashboard() {
  const { data, loading, error, reload } = useApi<
    [Task[], TaskExecution[], DailyStat[], HealthStatus]
  >(
    () =>
      Promise.all([
        listTasks(),
        listExecutions({ limit: 20 }).then((page) => page.items),
        dailyStats(),
        getHealth(),
      ]),
    [],
  );

  // 常驻仪表盘:事件长轮询驱动刷新(有变化才 refetch)
  useEvents(reload);

  useEffect(() => {
    if (error) toast.error(`Failed to load dashboard: ${error.message}`);
  }, [error]);

  const lang = useLang();
  void lang;

  const [tasks, execs, daily, health] = data ?? [[], [], [], null];
  const enabled = tasks.filter((task) => task.enabled).length;
  const recent = execs.slice(0, 10);
  const taskName = (id: string) => tasks.find((task) => task.id === id)?.name ?? id.slice(0, 8);

  if (loading) {
    return (
      <div className="flex flex-col gap-4">
        <div className="grid grid-cols-1 gap-4 @xl/main:grid-cols-2 @5xl/main:grid-cols-4">
          {[...Array(4)].map((_, i) => (
            <Skeleton key={i} className="h-32" />
          ))}
        </div>
        <Skeleton className="h-72" />
        <Skeleton className="h-64" />
      </div>
    );
  }

  const dailyChartConfig = {
    success: { label: t("Success"), color: "var(--chart-2)" },
    failure: { label: t("Failed"), color: "var(--chart-3)" },
    duration: { label: t("Avg duration"), color: "var(--chart-1)" },
  } satisfies ChartConfig;

  const success14 = daily.reduce((sum, d) => sum + d.success, 0);
  const failure14 = daily.reduce((sum, d) => sum + d.failure, 0);

  const stats = [
    {
      label: "Total Tasks",
      value: tasks.length,
      icon: ListTodo,
      badge: "All",
      footer: "All configured tasks",
    },
    {
      label: "Enabled",
      value: enabled,
      icon: Play,
      badge: "Active",
      footer: "Active schedules",
    },
    {
      label: "Success",
      value: success14,
      icon: CheckCircle2,
      badge: "14d",
      footer: "Last 14 days",
    },
    {
      label: "Failed",
      value: failure14,
      icon: AlertCircle,
      badge: "14d",
      footer: "Last 14 days",
    },
  ];

  return (
    <div className="flex flex-col gap-4 @container/main md:gap-6">
      <div className="grid grid-cols-1 gap-4 px-0 *:data-[slot=card]:bg-linear-to-t *:data-[slot=card]:from-primary/5 *:data-[slot=card]:to-card *:data-[slot=card]:shadow-xs @xl/main:grid-cols-2 @5xl/main:grid-cols-4 dark:*:data-[slot=card]:bg-card">
        {stats.map((stat) => {
          const Icon = stat.icon;
          return (
            <Card key={stat.label} className="@container/card">
              <CardHeader>
                <CardDescription>{t(stat.label)}</CardDescription>
                <CardTitle className="text-2xl font-semibold tabular-nums @[250px]/card:text-3xl">
                  {stat.value}
                </CardTitle>
                <CardAction>
                  <Badge variant="outline">
                    <Icon />
                    {t(stat.badge)}
                  </Badge>
                </CardAction>
              </CardHeader>
              <CardFooter className="flex-col items-start gap-1.5 text-sm">
                <div className="text-muted-foreground">{t(stat.footer)}</div>
              </CardFooter>
            </Card>
          );
        })}
      </div>

      <Card>
        <CardHeader>
          <CardTitle>{t("Executions — last 14 days")}</CardTitle>
          <CardDescription>{t("Daily success, failure, and average duration")}</CardDescription>
        </CardHeader>
        <CardContent>
          <ChartContainer config={dailyChartConfig} className="aspect-auto h-56 w-full">
            <BarChart data={daily} margin={{ top: 8, right: 4, bottom: 0, left: 4 }}>
              <CartesianGrid vertical={false} />
              <XAxis
                dataKey="date"
                tickLine={false}
                axisLine={false}
                tickMargin={8}
                minTickGap={16}
                tickFormatter={(v: string) => v.slice(5)}
              />
              <YAxis yAxisId="counts" hide />
              <YAxis yAxisId="ms" orientation="right" hide />
              <ChartTooltip content={<ChartTooltipContent />} />
              <Bar
                dataKey="success"
                stackId="a"
                fill="var(--color-success)"
                radius={[2, 2, 0, 0]}
              />
              <Bar
                dataKey="failure"
                stackId="a"
                fill="var(--color-failure)"
                radius={[2, 2, 0, 0]}
              />
              <Line
                yAxisId="ms"
                type="monotone"
                dataKey="avg_duration_ms"
                stroke="var(--color-duration)"
                strokeWidth={2}
                dot={false}
                connectNulls
              />
            </BarChart>
          </ChartContainer>
          {daily.every((d) => d.success + d.failure === 0) && (
            <p className="mt-2 text-xs text-muted-foreground">
              {t("No executions in the last 14 days.")}
            </p>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t("Recent Executions")}</CardTitle>
          <CardDescription>{t("Latest 10 runs")}</CardDescription>
        </CardHeader>
        <CardContent className="px-0">
          {recent.length === 0 ? (
            <Empty className="border-0">
              <EmptyHeader>
                <EmptyMedia variant="icon">
                  <Inbox />
                </EmptyMedia>
                <EmptyTitle>{t("No executions yet.")}</EmptyTitle>
                <EmptyDescription>
                  {t("Tasks will appear here once they start running.")}
                </EmptyDescription>
              </EmptyHeader>
            </Empty>
          ) : (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">{t("Status")}</TableHead>
                  <TableHead>{t("Task")}</TableHead>
                  <TableHead className="hidden sm:table-cell">{t("HTTP Status")}</TableHead>
                  <TableHead className="pr-4 text-right">{t("Started")}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {recent.map((e) => {
                  const ok = e.status === "success";
                  return (
                    <TableRow key={e.id}>
                      <TableCell className="pl-4">
                        <Badge variant={ok ? "secondary" : "destructive"}>
                          {statusText(e.status)}
                        </Badge>
                      </TableCell>
                      <TableCell className="max-w-60 truncate font-medium">
                        {taskName(e.task_id)}
                      </TableCell>
                      <TableCell className="hidden font-mono text-xs text-muted-foreground sm:table-cell">
                        {e.http_status ?? "—"}
                      </TableCell>
                      <TableCell
                        className="pr-4 text-right text-xs text-muted-foreground tabular-nums"
                        title={fullTime(e.started_at)}
                      >
                        {timeAgo(e.started_at)}
                      </TableCell>
                    </TableRow>
                  );
                })}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t("System")}</CardTitle>
          <CardDescription>{t("Runtime version and service status")}</CardDescription>
        </CardHeader>
        <CardContent className="grid gap-4 sm:grid-cols-2 @3xl/main:grid-cols-4">
          {[
            { label: "Version", value: health ? `v${health.version}` : "—" },
            { label: "Status", value: health?.status ?? "—" },
            {
              label: "Maintenance",
              value: health ? (health.maintenance ? t("On") : t("Off")) : "—",
            },
            { label: "Last backup", value: health?.last_backup ?? "—" },
          ].map((item) => (
            <div key={item.label} className="space-y-1">
              <p className="text-xs text-muted-foreground">{t(item.label)}</p>
              <p className="text-sm font-medium tabular-nums">{item.value}</p>
            </div>
          ))}
        </CardContent>
      </Card>
    </div>
  );
}
