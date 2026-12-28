import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { Badge } from "@/components/ui/badge";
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
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Skeleton } from "@/components/ui/skeleton";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { Checkbox } from "@/components/ui/checkbox";
import { Switch } from "@/components/ui/switch";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSeparator,
  FieldSet,
} from "@/components/ui/field";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import {
  listTasks,
  createTask,
  deleteTask,
  enableTask,
  disableTask,
  updateTask,
  runTask,
  exportTasks,
  importTasks,
  batchTasks,
  cronPreview,
  testNotification,
  type Task,
} from "@/api";
import { toast } from "@/hooks/useToast";
import { useApi } from "@/hooks/useApi";
import { useEvents } from "@/hooks/useEvents";
import { TaskDetailDrawer } from "@/components/TaskDetailDrawer";
import { timeUntil, formatInTz } from "@/lib/time";
import { t as tr, tf } from "@/lib/i18n";
import {
  Plus,
  Trash2,
  Play,
  Square,
  Pencil,
  RefreshCw,
  Globe,
  Terminal,
  Clock,
  Inbox,
  Zap,
  Loader2,
  Copy,
  Check,
  Bell,
  AlarmClock,
  Link2,
  MoreHorizontal,
  Download,
  Upload,
  AlertCircle,
  ChevronLeft,
  ChevronRight,
} from "lucide-react";

interface TaskForm {
  name: string;
  task_type: "http" | "shell";
  schedule_type: "cron" | "once";
  cron_expr: string;
  delay_secs: string;
  http_method: string;
  http_url: string;
  http_body: string;
  shell_cmd: string;
  timezone: string;
  timeout_secs: string;
  max_retries: string;
  max_concurrent: string;
  trigger_task_ids: string[];
  tags: string;
  missed_alert: boolean;
  catchup: boolean;
  trigger_on: "success" | "failure" | "always";
  notify_type: "none" | "webhook" | "feishu" | "dingtalk";
  notify_url: string;
}

const emptyForm: TaskForm = {
  name: "",
  task_type: "http",
  schedule_type: "cron",
  cron_expr: "0 */5 * * * *",
  delay_secs: "60",
  http_method: "GET",
  http_url: "",
  http_body: "",
  shell_cmd: "",
  timezone: "UTC",
  timeout_secs: "30",
  max_retries: "0",
  max_concurrent: "1",
  trigger_task_ids: [],
  tags: "",
  missed_alert: false,
  catchup: false,
  trigger_on: "success",
  notify_type: "none",
  notify_url: "",
};

const cronPresets = [
  { label: "Every minute", expr: "0 * * * * *" },
  { label: "Every 5 min", expr: "0 */5 * * * *" },
  { label: "Every 15 min", expr: "0 */15 * * * *" },
  { label: "Hourly", expr: "0 0 * * * *" },
  { label: "Daily", expr: "0 0 0 * * *" },
  { label: "Weekdays 9am", expr: "0 0 9 * * 1-5" },
];

const timezones = [
  "UTC",
  "Asia/Shanghai",
  "Asia/Hong_Kong",
  "Asia/Tokyo",
  "Asia/Singapore",
  "Europe/London",
  "Europe/Berlin",
  "America/New_York",
  "America/Los_Angeles",
];

const cronReference = [
  ["0 */5 * * * *", "Every 5 minutes"],
  ["0 */15 * * * *", "Every 15 minutes"],
  ["0 * * * * *", "Every minute"],
  ["0 0 * * * *", "Every hour at :00"],
  ["0 0 0 * * *", "Daily at midnight"],
  ["0 0 9 * * 1-5", "9:00 AM, Mon–Fri"],
  ["0 0 0 1 * *", "Midnight on 1st of every month"],
  ["0 30 2 * * 0", "2:30 AM every Sunday"],
  ["0 0 0,12 * * *", "Midnight and noon daily"],
];

export default function Tasks() {
  const { data: tasksData, loading, error, reload: load } = useApi<Task[]>(listTasks, []);
  useEvents(load);
  const allTasks = tasksData ?? [];
  const [showDialog, setShowDialog] = useState(false);
  const [form, setForm] = useState<TaskForm>(emptyForm);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<Task | null>(null);
  const [batchDeleteOpen, setBatchDeleteOpen] = useState(false);
  const [detailTask, setDetailTask] = useState<Task | null>(null);
  const importFileRef = useRef<HTMLInputElement>(null);
  const [runningId, setRunningId] = useState<string | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [tagFilter, setTagFilter] = useState("all");
  const [batchBusy, setBatchBusy] = useState(false);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(10);
  const tasks =
    tagFilter === "all" ? allTasks : allTasks.filter((t) => (t.tags ?? []).includes(tagFilter));
  const pageCount = Math.max(1, Math.ceil(tasks.length / pageSize));
  const currentPage = Math.min(page, pageCount);
  const pageTasks = tasks.slice((currentPage - 1) * pageSize, currentPage * pageSize);
  const allTags = [...new Set(allTasks.flatMap((t) => t.tags ?? []))].sort();
  const otherTasks = allTasks.filter((t) => t.id !== editingId);
  const [cronPreviewState, setCronPreviewState] = useState<
    { times: string[] } | { error: string } | null
  >(null);
  const [testingNotify, setTestingNotify] = useState(false);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  useEffect(() => {
    if (error) toast.error(`${tr("Failed to load tasks: ")}${error.message}`);
  }, [error]);

  // 筛选或每页条数变化时回到第一页,避免页码越界。
  useEffect(() => {
    setPage(1);
  }, [tagFilter, pageSize]);

  // cron 实时预览:输入停顿 400ms 后请求未来 5 次触发时间
  useEffect(() => {
    if (form.schedule_type !== "cron" || !form.cron_expr.trim()) {
      setCronPreviewState(null);
      return;
    }
    const timer = setTimeout(async () => {
      try {
        const r = await cronPreview(form.cron_expr, form.timezone || "UTC");
        setCronPreviewState({ times: r.times });
      } catch (e) {
        setCronPreviewState({ error: e instanceof Error ? e.message : String(e) });
      }
    }, 400);
    return () => clearTimeout(timer);
  }, [form.cron_expr, form.timezone, form.schedule_type]);

  const handleSubmit = async () => {
    if (!form.name.trim()) {
      toast.error(tr("Name is required"));
      return;
    }
    if (form.schedule_type === "cron" && !form.cron_expr.trim()) {
      toast.error(tr("Cron expression is required"));
      return;
    }
    if (form.task_type === "http" && !form.http_url.trim()) {
      toast.error(tr("URL is required for HTTP tasks"));
      return;
    }
    if (form.task_type === "http" && !/^https?:\/\//.test(form.http_url.trim())) {
      toast.error(tr("URL must start with http:// or https://"));
      return;
    }

    const payload = {
      name: form.name,
      task_type: form.task_type,
      schedule_type: form.schedule_type,
      ...(form.schedule_type === "cron"
        ? { cron_expr: form.cron_expr }
        : { delay_secs: parseInt(form.delay_secs) || 0 }),
      ...(form.task_type === "http"
        ? {
            http_method: form.http_method,
            http_url: form.http_url,
            http_body: form.http_body || undefined,
          }
        : { shell_cmd: form.shell_cmd }),
      timezone: form.timezone,
      timeout_secs: parseInt(form.timeout_secs) || 30,
      max_retries: parseInt(form.max_retries) || 0,
      max_concurrent: parseInt(form.max_concurrent) || 0,
      trigger_task_ids: form.trigger_task_ids,
      tags: form.tags
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
      missed_alert: form.missed_alert,
      catchup: form.catchup,
      trigger_on: form.trigger_on,
      notify_type: form.notify_type,
      ...(form.notify_type !== "none" ? { notify_url: form.notify_url } : {}),
    };

    setSubmitting(true);
    try {
      if (editingId) {
        await updateTask(editingId, payload);
        toast.success(tr("Task updated"));
      } else {
        await createTask(payload);
        toast.success(tr("Task created"));
      }
      setShowDialog(false);
      setForm(emptyForm);
      setEditingId(null);
      await load();
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setSubmitting(false);
    }
  };

  const openEdit = (t: Task) => {
    setEditingId(t.id);
    setForm({
      name: t.name,
      task_type: t.task_type.type,
      schedule_type: t.schedule.type,
      cron_expr: t.schedule.type === "cron" ? t.schedule.expr : "0 */5 * * * *",
      delay_secs: t.schedule.type === "once" ? t.schedule.delay_secs.toString() : "60",
      http_method: t.task_type.type === "http" ? t.task_type.method : "GET",
      http_url: t.task_type.type === "http" ? t.task_type.url : "",
      http_body: t.task_type.type === "http" ? (t.task_type.body ?? "") : "",
      shell_cmd: t.task_type.type === "shell" ? t.task_type.cmd : "",
      timezone: t.timezone || "UTC",
      timeout_secs: (t.timeout_secs ?? 30).toString(),
      max_retries: (t.max_retries ?? 0).toString(),
      max_concurrent: (t.max_concurrent ?? 1).toString(),
      trigger_task_ids: t.trigger_task_ids ?? [],
      tags: (t.tags ?? []).join(", "),
      missed_alert: t.missed_alert ?? false,
      catchup: t.catchup ?? false,
      trigger_on: (t.trigger_on as TaskForm["trigger_on"]) || "success",
      notify_type: (t.notify_type as TaskForm["notify_type"]) || "none",
      notify_url: t.notify_url ?? "",
    });
    setShowDialog(true);
  };

  const openCreate = () => {
    setEditingId(null);
    setForm(emptyForm);
    setShowDialog(true);
  };

  // 包裹列表操作:失败 toast,成功后刷新。
  const act = async (fn: () => Promise<unknown>, successMsg?: string) => {
    try {
      await fn();
      if (successMsg) toast.success(tr(successMsg));
      await load();
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    }
  };

  const cloneTask = (source: Task) => {
    const src = source;
    const payload = {
      name: `${src.name} (copy)`,
      task_type: src.task_type.type,
      schedule_type: src.schedule.type,
      ...(src.schedule.type === "cron"
        ? { cron_expr: src.schedule.expr }
        : { delay_secs: src.schedule.delay_secs }),
      ...(src.task_type.type === "http"
        ? {
            http_method: src.task_type.method,
            http_url: src.task_type.url,
            http_body: src.task_type.body ?? undefined,
          }
        : { shell_cmd: src.task_type.cmd }),
      timezone: src.timezone,
      timeout_secs: src.timeout_secs,
      max_retries: src.max_retries,
      max_concurrent: src.max_concurrent,
      tags: src.tags ?? [],
      missed_alert: src.missed_alert,
      catchup: src.catchup,
      notify_type: src.notify_type,
      ...(src.notify_type !== "none" ? { notify_url: src.notify_url } : {}),
    };
    act(() => createTask(payload), "Task cloned");
  };

  // Run 是同步请求(等待执行完成),需要按任务粒度的 loading 反馈。
  const runTaskNow = async (id: string) => {
    setRunningId(id);
    try {
      await runTask(id);
      toast.success(tr("Task triggered"));
      await load();
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setRunningId(null);
    }
  };

  const copyUrl = async (t: Task) => {
    const url = t.task_type.type === "http" ? t.task_type.url : t.task_type.cmd;
    try {
      await navigator.clipboard.writeText(url);
      setCopiedId(t.id);
      setTimeout(() => setCopiedId((cur) => (cur === t.id ? null : cur)), 1500);
    } catch {
      toast.error(tr("Failed to copy"));
    }
  };

  const toggleSelected = (id: string, checked: boolean) => {
    const next = new Set(selected);
    if (checked) next.add(id);
    else next.delete(id);
    setSelected(next);
  };

  const runBatch = async (action: "enable" | "disable" | "delete", message: string) => {
    setBatchBusy(true);
    try {
      const r = await batchTasks([...selected], action);
      toast.success(tr(message) + ` (${r.changed})`);
      setSelected(new Set());
      await load();
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setBatchBusy(false);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div className="flex items-center gap-2">
          <Select value={tagFilter} onValueChange={(v) => setTagFilter(v || "all")}>
            <SelectTrigger className="w-40">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="all">{tr("All tags")}</SelectItem>
              {allTags.map((tag) => (
                <SelectItem key={tag} value={tag}>
                  {tag}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <input
            ref={importFileRef}
            type="file"
            accept="application/json"
            className="hidden"
            onChange={async (e) => {
              const file = e.target.files?.[0];
              if (!file) return;
              try {
                const text = await file.text();
                const payload = JSON.parse(text);
                const res = await importTasks(payload);
                toast.success(`Imported ${res.imported}, skipped ${res.skipped}`);
                await load();
              } catch (err) {
                toast.error(err instanceof Error ? err.message : String(err));
              }
              e.target.value = "";
            }}
          />
          <Button
            variant="outline"
            size="sm"
            onClick={async () => {
              try {
                const data = await exportTasks();
                const blob = new Blob([JSON.stringify(data, null, 2)], {
                  type: "application/json",
                });
                const url = URL.createObjectURL(blob);
                const a = document.createElement("a");
                a.href = url;
                a.download = `i-rs-schedule-tasks-${new Date().toISOString().slice(0, 10)}.json`;
                a.click();
                URL.revokeObjectURL(url);
              } catch (err) {
                toast.error(err instanceof Error ? err.message : String(err));
              }
            }}
          >
            <Download /> {tr("Export")}
          </Button>
          <Button variant="outline" size="sm" onClick={() => importFileRef.current?.click()}>
            <Upload /> {tr("Import")}
          </Button>
          <Button
            size="icon-sm"
            variant="outline"
            onClick={load}
            disabled={loading}
            title={tr("Refresh")}
          >
            <RefreshCw className={loading ? "animate-spin" : ""} />
          </Button>
          <Button size="sm" onClick={openCreate}>
            <Plus /> {tr("New Task")}
          </Button>
        </div>
      </div>

      {selected.size > 0 && (
        <Alert className="grid-cols-[1fr_auto] items-center gap-2 py-2">
          <AlertTitle className="mb-0 text-sm tabular-nums">
            {tf("{n} selected", { n: selected.size })}
          </AlertTitle>
          <div className="flex flex-wrap items-center gap-2">
            <Button
              size="sm"
              variant="outline"
              disabled={batchBusy}
              onClick={() => runBatch("enable", "Enabled")}
            >
              <Play /> {tr("Enable")}
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={batchBusy}
              onClick={() => runBatch("disable", "Disabled")}
            >
              <Square /> {tr("Disable")}
            </Button>
            <Button
              size="sm"
              variant="destructive"
              disabled={batchBusy}
              onClick={() => setBatchDeleteOpen(true)}
            >
              <Trash2 /> {tr("Delete")}
            </Button>
            <Button size="sm" variant="ghost" onClick={() => setSelected(new Set())}>
              {tr("Cancel")}
            </Button>
          </div>
        </Alert>
      )}

      {loading ? (
        <Card className="py-0">
          <CardContent className="space-y-4 px-4 py-4">
            {[1, 2, 3].map((i) => (
              <div key={i} className="flex items-center gap-4">
                <Skeleton className="size-4 rounded" />
                <div className="flex-1 space-y-2">
                  <Skeleton className="h-4 w-48" />
                  <Skeleton className="h-3 w-72" />
                </div>
                <Skeleton className="h-5 w-16" />
              </div>
            ))}
          </CardContent>
        </Card>
      ) : tasks.length === 0 ? (
        <Empty className="border border-dashed">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <Inbox />
            </EmptyMedia>
            <EmptyTitle>{tr("No tasks yet")}</EmptyTitle>
            <EmptyDescription>{tr("Create one to start scheduling.")}</EmptyDescription>
          </EmptyHeader>
          <EmptyContent>
            <Button size="sm" onClick={openCreate}>
              <Plus /> {tr("Create Task")}
            </Button>
          </EmptyContent>
        </Empty>
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="w-10 pl-4">
                    <Checkbox
                      aria-label={tr("Select all")}
                      checked={pageTasks.length > 0 && pageTasks.every((t) => selected.has(t.id))}
                      onCheckedChange={(checked) => {
                        setSelected(
                          checked
                            ? new Set([...selected, ...pageTasks.map((t) => t.id)])
                            : new Set(
                                [...selected].filter((id) => !pageTasks.some((t) => t.id === id)),
                              ),
                        );
                      }}
                    />
                  </TableHead>
                  <TableHead>{tr("Task")}</TableHead>
                  <TableHead className="hidden md:table-cell">{tr("Type")}</TableHead>
                  <TableHead>{tr("Schedule")}</TableHead>
                  <TableHead className="hidden lg:table-cell">{tr("Tags")}</TableHead>
                  <TableHead>{tr("Status")}</TableHead>
                  <TableHead className="pr-4 text-right">
                    <span className="sr-only">{tr("Actions")}</span>
                  </TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {pageTasks.map((t) => {
                  const url = t.task_type.type === "http" ? t.task_type.url : t.task_type.cmd;
                  const TypeIcon = t.task_type.type === "http" ? Globe : Terminal;
                  return (
                    <TableRow
                      key={t.id}
                      className="cursor-pointer"
                      data-state={selected.has(t.id) ? "selected" : undefined}
                      onClick={() => setDetailTask(t)}
                    >
                      <TableCell className="pl-4" onClick={(e) => e.stopPropagation()}>
                        <Checkbox
                          aria-label={t.name}
                          checked={selected.has(t.id)}
                          onCheckedChange={(checked) => toggleSelected(t.id, checked)}
                        />
                      </TableCell>
                      <TableCell className="min-w-60 max-w-96 whitespace-normal">
                        <div className="flex items-center gap-2.5">
                          <span
                            className={`flex size-7 shrink-0 items-center justify-center rounded-md ${
                              t.task_type.type === "http"
                                ? "bg-primary/10 text-primary"
                                : "bg-violet-500/10 text-violet-500"
                            }`}
                          >
                            <TypeIcon className="size-3.5" />
                          </span>
                          <div className="min-w-0 space-y-0.5">
                            <div className="flex items-center gap-1.5">
                              <span className="truncate font-medium">{t.name}</span>
                              {t.notify_type !== "none" && (
                                <Bell className="size-3 shrink-0 text-amber-500" />
                              )}
                              {t.trigger_task_ids.length > 0 && (
                                <Link2 className="size-3 shrink-0 text-sky-500" />
                              )}
                            </div>
                            <div className="flex items-center gap-1">
                              <span className="truncate font-mono text-xs text-muted-foreground">
                                {url}
                              </span>
                              <Button
                                size="icon-xs"
                                variant="ghost"
                                title={tr("Copy")}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  copyUrl(t);
                                }}
                              >
                                {copiedId === t.id ? (
                                  <Check className="text-emerald-500" />
                                ) : (
                                  <Copy />
                                )}
                              </Button>
                            </div>
                          </div>
                        </div>
                      </TableCell>
                      <TableCell className="hidden md:table-cell">
                        <Badge variant="outline">{t.task_type.type.toUpperCase()}</Badge>
                      </TableCell>
                      <TableCell className="whitespace-normal">
                        <div className="flex flex-col items-start gap-1">
                          <Badge variant="outline" className="font-mono text-[10px]">
                            <Clock />
                            {t.schedule.type === "cron"
                              ? t.schedule.expr
                              : `${t.schedule.delay_secs}s`}
                          </Badge>
                          {t.next_run_at && t.enabled && (
                            <span className="inline-flex items-center gap-1 text-xs text-muted-foreground">
                              <AlarmClock className="size-3" />
                              {timeUntil(t.next_run_at)}
                            </span>
                          )}
                        </div>
                      </TableCell>
                      <TableCell className="hidden whitespace-normal lg:table-cell">
                        <div className="flex flex-wrap gap-1">
                          {(t.tags ?? []).map((tag) => (
                            <Badge key={tag} variant="secondary">
                              {tag}
                            </Badge>
                          ))}
                        </div>
                      </TableCell>
                      <TableCell>
                        <Badge variant={t.enabled ? "default" : "secondary"}>
                          {t.enabled ? tr("Enabled") : tr("Disabled")}
                        </Badge>
                      </TableCell>
                      <TableCell className="pr-4 text-right" onClick={(e) => e.stopPropagation()}>
                        <DropdownMenu>
                          <DropdownMenuTrigger render={<Button size="icon-sm" variant="ghost" />}>
                            <MoreHorizontal />
                            <span className="sr-only">{tr("Actions")}</span>
                          </DropdownMenuTrigger>
                          <DropdownMenuContent align="end" className="w-44">
                            <DropdownMenuGroup>
                              <DropdownMenuLabel className="truncate">{t.name}</DropdownMenuLabel>
                              <DropdownMenuSeparator />
                              <DropdownMenuItem
                                disabled={runningId === t.id}
                                onClick={() => runTaskNow(t.id)}
                              >
                                {runningId === t.id ? (
                                  <Loader2 className="animate-spin" />
                                ) : (
                                  <Zap />
                                )}
                                {tr("Run Now")}
                              </DropdownMenuItem>
                              <DropdownMenuItem
                                onClick={() =>
                                  act(
                                    () => (t.enabled ? disableTask(t.id) : enableTask(t.id)),
                                    t.enabled ? "Task disabled" : "Task enabled",
                                  )
                                }
                              >
                                {t.enabled ? <Square /> : <Play />}
                                {t.enabled ? tr("Disable") : tr("Enable")}
                              </DropdownMenuItem>
                              <DropdownMenuItem onClick={() => openEdit(t)}>
                                <Pencil /> {tr("Edit")}
                              </DropdownMenuItem>
                              <DropdownMenuItem onClick={() => cloneTask(t)}>
                                <Copy /> {tr("Clone")}
                              </DropdownMenuItem>
                            </DropdownMenuGroup>
                            <DropdownMenuSeparator />
                            <DropdownMenuItem
                              variant="destructive"
                              onClick={() => setDeleteTarget(t)}
                            >
                              <Trash2 /> {tr("Delete")}
                            </DropdownMenuItem>
                          </DropdownMenuContent>
                        </DropdownMenu>
                      </TableCell>
                    </TableRow>
                  );
                })}
              </TableBody>
            </Table>
            <div className="flex flex-col gap-2 border-t px-4 py-3 sm:flex-row sm:items-center sm:justify-between">
              <p className="text-xs text-muted-foreground tabular-nums">
                {tf("Showing {from}-{to} of {total}", {
                  from: tasks.length === 0 ? 0 : (currentPage - 1) * pageSize + 1,
                  to: Math.min(currentPage * pageSize, tasks.length),
                  total: tasks.length,
                })}
              </p>
              <div className="flex items-center gap-2">
                <Select value={String(pageSize)} onValueChange={(v) => v && setPageSize(Number(v))}>
                  <SelectTrigger size="sm" className="w-30" aria-label={tr("Rows per page")}>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {[10, 20, 50, 100].map((size) => (
                      <SelectItem key={size} value={String(size)}>
                        {tf("{n} / page", { n: size })}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
                <Button
                  size="icon-sm"
                  variant="outline"
                  disabled={currentPage <= 1}
                  onClick={() => setPage(currentPage - 1)}
                  title={tr("Previous")}
                >
                  <ChevronLeft />
                </Button>
                <span className="min-w-20 text-center text-xs text-muted-foreground tabular-nums">
                  {tf("Page {current} of {total}", { current: currentPage, total: pageCount })}
                </span>
                <Button
                  size="icon-sm"
                  variant="outline"
                  disabled={currentPage >= pageCount}
                  onClick={() => setPage(currentPage + 1)}
                  title={tr("Next")}
                >
                  <ChevronRight />
                </Button>
              </div>
            </div>
          </CardContent>
        </Card>
      )}

      <Sheet open={showDialog} onOpenChange={setShowDialog}>
        <SheetContent
          side="right"
          className="flex w-full flex-col gap-0 p-0 data-[side=right]:sm:max-w-xl"
        >
          <SheetHeader className="border-b px-4 py-4 pr-12">
            <SheetTitle>{editingId ? tr("Edit Task") : tr("Create Task")}</SheetTitle>
            <SheetDescription>
              {editingId ? tr("Update task configuration.") : tr("Configure a new scheduled task.")}
            </SheetDescription>
          </SheetHeader>

          <div className="min-h-0 flex-1 overflow-y-auto px-4 py-4">
            <FieldGroup className="gap-6">
              <FieldSet>
                <FieldLegend variant="label">{tr("General")}</FieldLegend>
                <FieldGroup className="gap-4">
                  <Field>
                    <FieldLabel htmlFor="task-name">{tr("Name")}</FieldLabel>
                    <Input
                      id="task-name"
                      value={form.name}
                      onChange={(e) => setForm({ ...form, name: e.target.value })}
                      placeholder="My Task"
                    />
                  </Field>

                  <Field>
                    <FieldLabel>{tr("Type")}</FieldLabel>
                    <Tabs
                      value={form.task_type}
                      onValueChange={(v) => setForm({ ...form, task_type: v as "http" | "shell" })}
                    >
                      <TabsList>
                        <TabsTrigger value="http">HTTP</TabsTrigger>
                        <TabsTrigger value="shell">Shell</TabsTrigger>
                      </TabsList>
                    </Tabs>
                  </Field>

                  {form.task_type === "http" ? (
                    <>
                      <div className="grid gap-4 sm:grid-cols-[8rem_1fr]">
                        <Field>
                          <FieldLabel>{tr("Method")}</FieldLabel>
                          <Select
                            value={form.http_method}
                            onValueChange={(v) => setForm({ ...form, http_method: v || "GET" })}
                          >
                            <SelectTrigger className="w-full">
                              <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                              <SelectItem value="GET">GET</SelectItem>
                              <SelectItem value="POST">POST</SelectItem>
                              <SelectItem value="PUT">PUT</SelectItem>
                              <SelectItem value="DELETE">DELETE</SelectItem>
                            </SelectContent>
                          </Select>
                        </Field>
                        <Field>
                          <FieldLabel htmlFor="task-url">{tr("URL")}</FieldLabel>
                          <Input
                            id="task-url"
                            value={form.http_url}
                            onChange={(e) => setForm({ ...form, http_url: e.target.value })}
                            placeholder="https://example.com/api"
                            className="font-mono"
                          />
                        </Field>
                      </div>
                      <Field>
                        <FieldLabel htmlFor="task-body">{tr("Body (optional)")}</FieldLabel>
                        <Textarea
                          id="task-body"
                          value={form.http_body}
                          onChange={(e) => setForm({ ...form, http_body: e.target.value })}
                          placeholder={'{\n  "key": "value"\n}'}
                          className="min-h-24 font-mono"
                        />
                      </Field>
                    </>
                  ) : (
                    <Field>
                      <FieldLabel htmlFor="task-cmd">{tr("Command")}</FieldLabel>
                      <Textarea
                        id="task-cmd"
                        value={form.shell_cmd}
                        onChange={(e) => setForm({ ...form, shell_cmd: e.target.value })}
                        placeholder="echo hello"
                        className="min-h-24 font-mono"
                      />
                      <FieldDescription>
                        {tr("Use {{var.key}} in shell commands and HTTP fields.")}
                      </FieldDescription>
                    </Field>
                  )}
                </FieldGroup>
              </FieldSet>

              <FieldSeparator />

              <FieldSet>
                <FieldLegend variant="label">{tr("Schedule")}</FieldLegend>
                <FieldGroup className="gap-4">
                  <div className="grid gap-4 sm:grid-cols-2">
                    <Field>
                      <FieldLabel>{tr("Schedule")}</FieldLabel>
                      <Select
                        value={form.schedule_type}
                        onValueChange={(v) =>
                          setForm({ ...form, schedule_type: v as "cron" | "once" })
                        }
                      >
                        <SelectTrigger className="w-full">
                          <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                          <SelectItem value="cron">Cron</SelectItem>
                          <SelectItem value="once">{tr("Once (delay)")}</SelectItem>
                        </SelectContent>
                      </Select>
                    </Field>
                    <Field>
                      <FieldLabel>{tr("Timezone")}</FieldLabel>
                      <Select
                        value={form.timezone}
                        onValueChange={(v) => setForm({ ...form, timezone: v || "UTC" })}
                      >
                        <SelectTrigger className="w-full">
                          <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                          {timezones.map((z) => (
                            <SelectItem key={z} value={z}>
                              {z}
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    </Field>
                  </div>

                  {form.schedule_type === "cron" ? (
                    <>
                      <Field>
                        <FieldLabel htmlFor="task-cron">Cron</FieldLabel>
                        <Input
                          id="task-cron"
                          value={form.cron_expr}
                          onChange={(e) => setForm({ ...form, cron_expr: e.target.value })}
                          placeholder="0 */5 * * * *"
                          className="font-mono"
                        />
                        <ToggleGroup
                          variant="outline"
                          size="sm"
                          className="flex-wrap"
                          value={
                            cronPresets.some((p) => p.expr === form.cron_expr)
                              ? [form.cron_expr]
                              : []
                          }
                          onValueChange={(values) => {
                            const expr = values[0];
                            if (expr) setForm((f) => ({ ...f, cron_expr: expr }));
                          }}
                        >
                          {cronPresets.map((preset) => (
                            <ToggleGroupItem key={preset.expr} value={preset.expr}>
                              {preset.label}
                            </ToggleGroupItem>
                          ))}
                        </ToggleGroup>
                      </Field>

                      {cronPreviewState && "times" in cronPreviewState && (
                        <Alert>
                          <AlarmClock />
                          <AlertTitle>{tr("Next runs")}</AlertTitle>
                          <AlertDescription className="space-y-0.5 tabular-nums">
                            {cronPreviewState.times.map((iso) => (
                              <div key={iso}>{formatInTz(iso, form.timezone || "UTC")}</div>
                            ))}
                          </AlertDescription>
                        </Alert>
                      )}
                      {cronPreviewState && "error" in cronPreviewState && (
                        <Alert variant="destructive">
                          <AlertCircle />
                          <AlertTitle>{tr("Invalid cron expression")}</AlertTitle>
                          <AlertDescription>{cronPreviewState.error}</AlertDescription>
                        </Alert>
                      )}

                      <Collapsible className="group/collapsible text-xs text-muted-foreground">
                        <CollapsibleTrigger
                          render={
                            <Button
                              type="button"
                              variant="ghost"
                              size="sm"
                              className="h-auto gap-1 px-0 text-xs text-muted-foreground hover:text-foreground"
                            />
                          }
                        >
                          <ChevronRight className="size-3 transition-transform group-data-open/collapsible:rotate-90" />
                          {tr("Cron reference")}
                        </CollapsibleTrigger>
                        <CollapsibleContent>
                          <div className="mt-2 overflow-x-auto rounded-lg border bg-muted/50 p-3">
                            <p className="mb-2">
                              {tr("Format")}:{" "}
                              <code className="rounded bg-muted px-1">
                                sec min hour dom month dow
                              </code>
                            </p>
                            <Table>
                              <TableHeader>
                                <TableRow>
                                  <TableHead>{tr("Expression")}</TableHead>
                                  <TableHead>{tr("Meaning")}</TableHead>
                                </TableRow>
                              </TableHeader>
                              <TableBody>
                                {cronReference.map(([expr, meaning]) => (
                                  <TableRow key={expr}>
                                    <TableCell className="py-1.5 font-mono text-xs">
                                      <code className="rounded bg-muted px-1">{expr}</code>
                                    </TableCell>
                                    <TableCell className="py-1.5 text-xs">{meaning}</TableCell>
                                  </TableRow>
                                ))}
                              </TableBody>
                            </Table>
                          </div>
                        </CollapsibleContent>
                      </Collapsible>
                    </>
                  ) : (
                    <Field>
                      <FieldLabel htmlFor="task-delay">{tr("Delay (seconds)")}</FieldLabel>
                      <Input
                        id="task-delay"
                        type="number"
                        value={form.delay_secs}
                        onChange={(e) => setForm({ ...form, delay_secs: e.target.value })}
                        placeholder="Seconds"
                      />
                    </Field>
                  )}

                  <div className="grid gap-4 sm:grid-cols-2">
                    <Field>
                      <FieldLabel htmlFor="task-timeout">{tr("Timeout (s)")}</FieldLabel>
                      <Input
                        id="task-timeout"
                        type="number"
                        value={form.timeout_secs}
                        onChange={(e) => setForm({ ...form, timeout_secs: e.target.value })}
                      />
                    </Field>
                    <Field>
                      <FieldLabel htmlFor="task-retries">{tr("Retries")}</FieldLabel>
                      <Input
                        id="task-retries"
                        type="number"
                        value={form.max_retries}
                        onChange={(e) => setForm({ ...form, max_retries: e.target.value })}
                      />
                    </Field>
                    <Field>
                      <FieldLabel htmlFor="task-concurrent">{tr("Max concurrent")}</FieldLabel>
                      <Input
                        id="task-concurrent"
                        type="number"
                        value={form.max_concurrent}
                        onChange={(e) => setForm({ ...form, max_concurrent: e.target.value })}
                      />
                      <FieldDescription>{tr("0 = unlimited")}</FieldDescription>
                    </Field>
                    <Field>
                      <FieldLabel htmlFor="task-tags">{tr("Tags")}</FieldLabel>
                      <Input
                        id="task-tags"
                        value={form.tags}
                        placeholder="prod, daily"
                        onChange={(e) => setForm({ ...form, tags: e.target.value })}
                      />
                      <FieldDescription>{tr("Comma separated")}</FieldDescription>
                    </Field>
                  </div>
                </FieldGroup>
              </FieldSet>

              <FieldSeparator />

              <FieldSet>
                <FieldLegend variant="label">{tr("Automation")}</FieldLegend>
                <FieldGroup className="gap-4">
                  <Field>
                    <FieldLabel>{tr("Trigger chain")}</FieldLabel>
                    <Select
                      value={form.trigger_on}
                      onValueChange={(v) =>
                        setForm({ ...form, trigger_on: v as TaskForm["trigger_on"] })
                      }
                    >
                      <SelectTrigger className="w-48">
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value="success">{tr("On success")}</SelectItem>
                        <SelectItem value="failure">{tr("On failure")}</SelectItem>
                        <SelectItem value="always">{tr("Always")}</SelectItem>
                      </SelectContent>
                    </Select>
                    {otherTasks.length > 0 && (
                      <ScrollArea className="h-32 rounded-lg border">
                        <div className="flex flex-col gap-2.5 p-3">
                          {otherTasks.map((t) => (
                            <Field key={t.id} orientation="horizontal">
                              <Checkbox
                                id={`trigger-${t.id}`}
                                checked={form.trigger_task_ids.includes(t.id)}
                                onCheckedChange={(checked) => {
                                  setForm((f) => ({
                                    ...f,
                                    trigger_task_ids: checked
                                      ? [...f.trigger_task_ids, t.id]
                                      : f.trigger_task_ids.filter((id) => id !== t.id),
                                  }));
                                }}
                              />
                              <FieldLabel htmlFor={`trigger-${t.id}`} className="font-normal">
                                {t.name}
                              </FieldLabel>
                            </Field>
                          ))}
                        </div>
                      </ScrollArea>
                    )}
                    <FieldDescription>
                      {tr("Run the selected tasks when this task finishes.")}
                    </FieldDescription>
                  </Field>

                  <Field orientation="horizontal">
                    <FieldContent>
                      <FieldLabel htmlFor="task-missed">{tr("Missed-run alert")}</FieldLabel>
                      <FieldDescription>
                        {tr("Alert when a scheduled run never starts (5 min grace)")}
                      </FieldDescription>
                    </FieldContent>
                    <Switch
                      id="task-missed"
                      checked={form.missed_alert}
                      onCheckedChange={(checked) => setForm({ ...form, missed_alert: checked })}
                    />
                  </Field>

                  <Field orientation="horizontal">
                    <FieldContent>
                      <FieldLabel htmlFor="task-catchup">{tr("Catch-up on restart")}</FieldLabel>
                      <FieldDescription>
                        {tr("Run the missed schedule once on startup (within 24h)")}
                      </FieldDescription>
                    </FieldContent>
                    <Switch
                      id="task-catchup"
                      checked={form.catchup}
                      onCheckedChange={(checked) => setForm({ ...form, catchup: checked })}
                    />
                  </Field>
                </FieldGroup>
              </FieldSet>

              <FieldSeparator />

              <FieldSet>
                <FieldLegend variant="label">{tr("Notification")}</FieldLegend>
                <FieldGroup className="gap-4">
                  <Field>
                    <FieldLabel>{tr("Notification")}</FieldLabel>
                    <Select
                      value={form.notify_type}
                      onValueChange={(v) =>
                        setForm({ ...form, notify_type: v as TaskForm["notify_type"] })
                      }
                    >
                      <SelectTrigger className="w-48">
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value="none">{tr("None")}</SelectItem>
                        <SelectItem value="webhook">Webhook</SelectItem>
                        <SelectItem value="feishu">飞书</SelectItem>
                        <SelectItem value="dingtalk">钉钉</SelectItem>
                      </SelectContent>
                    </Select>
                  </Field>
                  {form.notify_type !== "none" && (
                    <>
                      <Field>
                        <FieldLabel htmlFor="task-notify-url">{tr("URL")}</FieldLabel>
                        <Input
                          id="task-notify-url"
                          value={form.notify_url}
                          onChange={(e) => setForm({ ...form, notify_url: e.target.value })}
                          placeholder="https://open.feishu.cn/open-apis/bot/v2/hook/..."
                          className="font-mono"
                        />
                        <FieldDescription>
                          {tr("Push on failure and again on recovery.")}
                        </FieldDescription>
                      </Field>
                      {editingId && (
                        <Button
                          variant="outline"
                          size="sm"
                          className="w-fit"
                          disabled={testingNotify}
                          onClick={async () => {
                            if (!editingId) return;
                            setTestingNotify(true);
                            try {
                              const r = await testNotification(editingId);
                              if (r.delivered) toast.success(tr("Test notification delivered"));
                              else toast.error(`${tr("Test failed")}: ${r.detail}`);
                            } catch (e) {
                              toast.error(e instanceof Error ? e.message : String(e));
                            } finally {
                              setTestingNotify(false);
                            }
                          }}
                        >
                          {testingNotify && <Loader2 className="animate-spin" />}
                          {testingNotify ? tr("Sending...") : tr("Send test notification")}
                        </Button>
                      )}
                    </>
                  )}
                </FieldGroup>
              </FieldSet>
            </FieldGroup>
          </div>

          <SheetFooter className="flex-row justify-end border-t p-4">
            <Button variant="outline" onClick={() => setShowDialog(false)} disabled={submitting}>
              {tr("Cancel")}
            </Button>
            <Button onClick={handleSubmit} disabled={!form.name || submitting}>
              {submitting && <Loader2 className="animate-spin" />}
              {submitting ? tr("Saving...") : editingId ? tr("Update") : tr("Create")}
            </Button>
          </SheetFooter>
        </SheetContent>
      </Sheet>

      <TaskDetailDrawer task={detailTask} onClose={() => setDetailTask(null)} />

      <Dialog open={deleteTarget !== null} onOpenChange={(open) => !open && setDeleteTarget(null)}>
        <DialogContent className="sm:max-w-sm" showCloseButton={false}>
          <DialogHeader>
            <DialogTitle>{tr("Delete Task")}</DialogTitle>
            <DialogDescription>
              {tf(
                "Delete task {name}? Its execution history will be removed as well. This cannot be undone.",
                { name: deleteTarget?.name ?? "" },
              )}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setDeleteTarget(null)}>
              {tr("Cancel")}
            </Button>
            <Button
              variant="destructive"
              onClick={() => {
                if (deleteTarget) {
                  act(() => deleteTask(deleteTarget.id), "Task deleted");
                }
                setDeleteTarget(null);
              }}
            >
              {tr("Delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={batchDeleteOpen} onOpenChange={setBatchDeleteOpen}>
        <DialogContent className="sm:max-w-sm" showCloseButton={false}>
          <DialogHeader>
            <DialogTitle>{tr("Delete Tasks")}</DialogTitle>
            <DialogDescription>
              {tf(
                "Delete {n} selected tasks? Their execution history will be removed as well. This cannot be undone.",
                { n: selected.size },
              )}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              variant="outline"
              onClick={() => setBatchDeleteOpen(false)}
              disabled={batchBusy}
            >
              {tr("Cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={batchBusy}
              onClick={() => {
                setBatchDeleteOpen(false);
                void runBatch("delete", "Deleted");
              }}
            >
              {batchBusy && <Loader2 className="animate-spin" />}
              {tr("Delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
