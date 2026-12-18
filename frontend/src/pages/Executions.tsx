import { useState, useEffect } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Skeleton } from "@/components/ui/skeleton";
import { Card, CardContent } from "@/components/ui/card";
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
import { Field, FieldGroup, FieldLabel } from "@/components/ui/field";
import { listTasks, type TaskExecution, type Task } from "@/api";
import { toast } from "@/hooks/useToast";
import { useApi } from "@/hooks/useApi";
import { useExecutionFeed } from "@/hooks/useExecutionFeed";
import { useEvents } from "@/hooks/useEvents";
import { LiveTerminal } from "@/components/LiveTerminal";
import { t, statusText, tf, useLang } from "@/lib/i18n";
import { timeAgo } from "@/lib/time";
import { fmtDuration } from "@/lib/duration";
import {
  RefreshCw,
  CheckCircle2,
  XCircle,
  Clock,
  PauseCircle,
  ChevronDown,
  Inbox,
  Eye,
  Loader2,
} from "lucide-react";

const statusIcons: Record<string, typeof CheckCircle2> = {
  success: CheckCircle2,
  failure: XCircle,
  running: Clock,
  interrupted: PauseCircle,
  skipped: PauseCircle,
};

function fmtTime(iso: string) {
  const d = new Date(iso);
  return d.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export default function Executions() {
  const lang = useLang();
  void lang;
  const [filterTaskId, setFilterTaskId] = useState("all");
  const [statusFilter, setStatusFilter] = useState("all");
  const [detailExec, setDetailExec] = useState<TaskExecution | null>(null);

  const { data: tasksData, reload: reloadTasks, error: tasksError } = useApi<Task[]>(listTasks, []);
  const tasks = tasksData ?? [];
  const {
    items: execs,
    hasMore,
    loading,
    refreshing,
    loadingMore,
    error,
    loadMore,
    refresh,
    reload,
  } = useExecutionFeed({
    taskId: filterTaskId === "all" ? undefined : filterTaskId,
    status: statusFilter,
  });

  useEvents(() => {
    void refresh();
    void reloadTasks();
  });

  useEffect(() => {
    if (error) toast.error(`${t("Failed to load executions: ")}${error.message}`);
  }, [error]);
  useEffect(() => {
    if (tasksError) toast.error(`${t("Failed to load executions: ")}${tasksError.message}`);
  }, [tasksError]);

  const hasFilters = statusFilter !== "all" || filterTaskId !== "all";

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
        <Tabs value={statusFilter} onValueChange={setStatusFilter}>
          <TabsList className="flex-wrap">
            <TabsTrigger value="all">{t("All")}</TabsTrigger>
            <TabsTrigger value="success">{t("Success")}</TabsTrigger>
            <TabsTrigger value="failure">{t("Failure")}</TabsTrigger>
            <TabsTrigger value="running">{t("Running")}</TabsTrigger>
            <TabsTrigger value="skipped">{t("Skipped")}</TabsTrigger>
          </TabsList>
        </Tabs>
        <div className="flex items-center gap-2">
          <Select
            value={filterTaskId}
            onValueChange={(v) => {
              setFilterTaskId(v || "all");
            }}
          >
            <SelectTrigger className="w-full sm:w-48">
              <SelectValue placeholder={t("All Tasks")} />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="all">{t("All Tasks")}</SelectItem>
              {tasks.map((task) => (
                <SelectItem key={task.id} value={task.id}>
                  {task.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Button
            size="icon-sm"
            variant="outline"
            onClick={() => void reload()}
            disabled={loading || refreshing}
            title={t("Refresh")}
          >
            <RefreshCw className={loading || refreshing ? "animate-spin" : ""} />
          </Button>
        </div>
      </div>

      {loading ? (
        <Card className="py-0">
          <CardContent className="space-y-4 px-4 py-4">
            {[1, 2, 3].map((i) => (
              <div key={i} className="flex items-center gap-4">
                <Skeleton className="h-5 w-20" />
                <div className="flex-1 space-y-2">
                  <Skeleton className="h-4 w-40" />
                  <Skeleton className="h-3 w-28" />
                </div>
                <Skeleton className="h-4 w-16" />
              </div>
            ))}
          </CardContent>
        </Card>
      ) : execs.length === 0 ? (
        <Empty className="border border-dashed">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <Inbox />
            </EmptyMedia>
            <EmptyTitle>
              {hasFilters ? t("No matching executions.") : t("No execution logs yet")}
            </EmptyTitle>
            {!hasFilters && (
              <EmptyDescription>
                {t("Tasks will appear here once they start running.")}
              </EmptyDescription>
            )}
          </EmptyHeader>
        </Empty>
      ) : (
        <>
          <Card className="py-0">
            <CardContent className="px-0">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead className="pl-4">{t("Status")}</TableHead>
                    <TableHead>{t("Task")}</TableHead>
                    <TableHead className="hidden sm:table-cell">{t("Attempt")}</TableHead>
                    <TableHead className="hidden md:table-cell">{t("HTTP Status")}</TableHead>
                    <TableHead>{t("Started")}</TableHead>
                    <TableHead className="hidden lg:table-cell">{t("Duration")}</TableHead>
                    <TableHead className="pr-4 text-right">
                      <span className="sr-only">{t("Execution Details")}</span>
                    </TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {execs.map((e) => {
                    const task = tasks.find((item) => item.id === e.task_id);
                    const Icon = statusIcons[e.status] ?? XCircle;
                    const badgeVariant =
                      e.status === "success"
                        ? "default"
                        : e.status === "running"
                          ? "outline"
                          : e.status === "skipped"
                            ? "secondary"
                            : "destructive";
                    return (
                      <TableRow
                        key={e.id}
                        className="cursor-pointer"
                        onClick={() => setDetailExec(e)}
                      >
                        <TableCell className="pl-4">
                          <Badge variant={badgeVariant}>
                            <Icon />
                            {statusText(e.status)}
                          </Badge>
                        </TableCell>
                        <TableCell className="max-w-64 truncate font-medium">
                          {task?.name ?? e.task_id.slice(0, 8)}
                        </TableCell>
                        <TableCell className="hidden text-xs text-muted-foreground tabular-nums sm:table-cell">
                          {e.attempt > 0 ? tf("attempt {n}", { n: e.attempt + 1 }) : "—"}
                        </TableCell>
                        <TableCell className="hidden font-mono text-xs text-muted-foreground md:table-cell">
                          {e.http_status ?? "—"}
                        </TableCell>
                        <TableCell
                          className="text-xs text-muted-foreground tabular-nums"
                          title={fmtTime(e.started_at)}
                        >
                          {timeAgo(e.started_at)}
                        </TableCell>
                        <TableCell className="hidden text-xs text-muted-foreground tabular-nums lg:table-cell">
                          {fmtDuration(e.started_at, e.finished_at) ?? "—"}
                        </TableCell>
                        <TableCell className="pr-4 text-right">
                          <Button size="icon-xs" variant="ghost" title={t("Execution Details")}>
                            <Eye />
                            <span className="sr-only">{t("Execution Details")}</span>
                          </Button>
                        </TableCell>
                      </TableRow>
                    );
                  })}
                </TableBody>
              </Table>
            </CardContent>
          </Card>
          {hasMore && (
            <div className="flex justify-center">
              <Button
                variant="outline"
                size="sm"
                onClick={() => void loadMore()}
                disabled={loadingMore}
              >
                {loadingMore ? <Loader2 className="animate-spin" /> : <ChevronDown />}{" "}
                {t("Load More")}
              </Button>
            </div>
          )}
        </>
      )}

      <Dialog open={detailExec !== null} onOpenChange={(open) => !open && setDetailExec(null)}>
        <DialogContent className="sm:max-w-2xl">
          {detailExec && (
            <>
              <DialogHeader>
                <DialogTitle>{t("Execution Details")}</DialogTitle>
                <DialogDescription>
                  {tasks.find((item) => item.id === detailExec.task_id)?.name ??
                    detailExec.task_id.slice(0, 8)}
                </DialogDescription>
              </DialogHeader>
              <FieldGroup className="grid grid-cols-2 gap-4 sm:grid-cols-4">
                <Field>
                  <FieldLabel>{t("Status")}</FieldLabel>
                  <div>
                    <Badge
                      variant={
                        detailExec.status === "success"
                          ? "default"
                          : detailExec.status === "running"
                            ? "outline"
                            : "destructive"
                      }
                    >
                      {statusText(detailExec.status)}
                    </Badge>
                  </div>
                </Field>
                <Field>
                  <FieldLabel>{t("HTTP Status")}</FieldLabel>
                  <div className="font-mono tabular-nums">{detailExec.http_status ?? "—"}</div>
                </Field>
                <Field>
                  <FieldLabel>{t("Started")}</FieldLabel>
                  <div className="text-xs tabular-nums">{fmtTime(detailExec.started_at)}</div>
                </Field>
                <Field>
                  <FieldLabel>{t("Duration")}</FieldLabel>
                  <div className="tabular-nums">
                    {fmtDuration(detailExec.started_at, detailExec.finished_at) ?? "—"}
                  </div>
                </Field>
              </FieldGroup>
              <div className="space-y-1.5">
                <p className="text-xs text-muted-foreground">{t("Output")}</p>
                {detailExec.status === "running" ? (
                  <LiveTerminal
                    execId={detailExec.id}
                    onDone={() => {
                      reload();
                      setDetailExec(null);
                    }}
                  />
                ) : (
                  <pre className="max-h-[50vh] overflow-auto whitespace-pre-wrap rounded-lg border border-border/50 bg-muted/50 p-3 font-mono text-xs text-muted-foreground">
                    {detailExec.output ?? t("(no output)")}
                  </pre>
                )}
              </div>
            </>
          )}
        </DialogContent>
      </Dialog>
    </div>
  );
}
