import { useEffect, useState } from "react";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Badge } from "@/components/ui/badge";
import { Checkbox } from "@/components/ui/checkbox";
import { Switch } from "@/components/ui/switch";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
} from "@/components/ui/field";
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty";
import {
  listApiTokens,
  createApiToken,
  revokeApiToken,
  listAudit,
  getMaintenance,
  setMaintenance,
  listVars,
  setVar,
  deleteVar,
  listSessions,
  revokeSession,
  type ApiTokenInfo,
  type AuditEntry,
  type VarInfo,
  type SessionInfo,
} from "@/api";
import { toast } from "@/hooks/useToast";
import { timeAgo } from "@/lib/time";
import { t } from "@/lib/i18n";
import { Plus, Trash2, Inbox, ShieldCheck } from "lucide-react";

/** 设置对话框:Token / 审计 / 变量 / 会话 + 维护模式。 */
export function SettingsDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [tokens, setTokens] = useState<ApiTokenInfo[]>([]);
  const [audit, setAudit] = useState<AuditEntry[]>([]);
  const [newName, setNewName] = useState("");
  const [minted, setMinted] = useState<string | null>(null);
  const [maintenance, setMaintenanceState] = useState(false);
  const [maintenanceBusy, setMaintenanceBusy] = useState(false);
  const [vars, setVars] = useState<VarInfo[]>([]);
  const [varKey, setVarKey] = useState("");
  const [varValue, setVarValue] = useState("");
  const [varSecret, setVarSecret] = useState(false);
  const [sessions, setSessions] = useState<SessionInfo[]>([]);

  const load = async () => {
    try {
      setTokens(await listApiTokens());
      setAudit(await listAudit(50));
      setMaintenanceState((await getMaintenance()).enabled);
      setVars(await listVars());
      listSessions()
        .then(setSessions)
        .catch(() => {});
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    }
  };

  useEffect(() => {
    if (open) load();
  }, [open]);

  const create = async () => {
    if (!newName.trim()) return;
    try {
      const r = await createApiToken(newName.trim());
      setMinted(r.token);
      setNewName("");
      await load();
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    }
  };

  const revoke = async (id: string) => {
    try {
      await revokeApiToken(id);
      await load();
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    }
  };

  const toggleMaintenance = async (enabled: boolean) => {
    setMaintenanceBusy(true);
    try {
      await setMaintenance(enabled);
      setMaintenanceState(enabled);
      toast.success(t(enabled ? "Maintenance mode enabled" : "Maintenance mode disabled"));
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setMaintenanceBusy(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[85vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>{t("Settings")}</DialogTitle>
          <DialogDescription>
            {t("API tokens, variables, sessions, and audit trail.")}
          </DialogDescription>
        </DialogHeader>

        <div className="rounded-lg border p-3">
          <Field orientation="horizontal">
            <FieldContent>
              <FieldLabel htmlFor="settings-maintenance">{t("Maintenance mode")}</FieldLabel>
              <FieldDescription>
                {t("Pause all scheduled runs; manual runs are unaffected.")}
              </FieldDescription>
            </FieldContent>
            <Switch
              id="settings-maintenance"
              checked={maintenance}
              disabled={maintenanceBusy}
              onCheckedChange={toggleMaintenance}
            />
          </Field>
        </div>

        <Tabs defaultValue="tokens" className="gap-3">
          <TabsList className="w-full">
            <TabsTrigger value="tokens" className="flex-1">
              {t("API Tokens")}
            </TabsTrigger>
            <TabsTrigger value="vars" className="flex-1">
              {t("Variables")}
            </TabsTrigger>
            <TabsTrigger value="sessions" className="flex-1">
              {t("Sessions")}
            </TabsTrigger>
            <TabsTrigger value="audit" className="flex-1">
              {t("Audit Log")}
            </TabsTrigger>
          </TabsList>

          <TabsContent value="tokens" className="space-y-3">
            <div className="flex gap-2">
              <Input
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                placeholder={t("Token name")}
                className="flex-1"
                onKeyDown={(e) => e.key === "Enter" && newName.trim() && create()}
              />
              <Button size="sm" onClick={create} disabled={!newName.trim()}>
                <Plus /> {t("Create")}
              </Button>
            </div>
            {minted && (
              <Alert className="border-emerald-500/40 bg-emerald-500/10">
                <ShieldCheck />
                <AlertTitle>
                  {t("Token created — copy it now, it will not be shown again")}
                </AlertTitle>
                <AlertDescription className="break-all font-mono text-xs text-muted-foreground">
                  {minted}
                </AlertDescription>
              </Alert>
            )}
            <ScrollArea className="h-56 rounded-lg border">
              <div className="space-y-2 p-2">
                {tokens.length === 0 ? (
                  <Empty className="border-0 p-6">
                    <EmptyHeader>
                      <EmptyMedia variant="icon">
                        <Inbox />
                      </EmptyMedia>
                      <EmptyTitle>{t("No tokens")}</EmptyTitle>
                    </EmptyHeader>
                  </Empty>
                ) : (
                  tokens.map((tok) => (
                    <div
                      key={tok.id}
                      className="flex items-center justify-between gap-2 rounded-md border px-2.5 py-2"
                    >
                      <div className="min-w-0">
                        <p className="truncate text-sm">{tok.name}</p>
                        <p className="text-xs text-muted-foreground tabular-nums">
                          {timeAgo(tok.created_at)}
                        </p>
                      </div>
                      <Button
                        size="icon-sm"
                        variant="ghost"
                        onClick={() => revoke(tok.id)}
                        title={t("Revoke")}
                      >
                        <Trash2 className="text-destructive" />
                      </Button>
                    </div>
                  ))
                )}
              </div>
            </ScrollArea>
          </TabsContent>

          <TabsContent value="vars" className="space-y-3">
            <FieldGroup className="gap-3">
              <div className="grid gap-2 sm:grid-cols-2">
                <Input
                  value={varKey}
                  onChange={(e) => setVarKey(e.target.value)}
                  placeholder="API_KEY"
                  className="font-mono text-xs"
                />
                <Input
                  value={varValue}
                  onChange={(e) => setVarValue(e.target.value)}
                  placeholder={t("Value")}
                  className="font-mono text-xs"
                  type={varSecret ? "password" : "text"}
                />
              </div>
              <div className="flex items-center justify-between gap-2">
                <Field orientation="horizontal" className="w-fit">
                  <Checkbox
                    id="var-secret"
                    checked={varSecret}
                    onCheckedChange={(checked) => setVarSecret(checked)}
                  />
                  <FieldLabel htmlFor="var-secret" className="font-normal">
                    {t("Secret")}
                  </FieldLabel>
                </Field>
                <Button
                  size="sm"
                  disabled={!varKey.trim() || varValue === ""}
                  onClick={async () => {
                    try {
                      await setVar(varKey.trim(), varValue, varSecret);
                      setVarKey("");
                      setVarValue("");
                      setVars(await listVars());
                    } catch (e) {
                      toast.error(e instanceof Error ? e.message : String(e));
                    }
                  }}
                >
                  <Plus /> {t("Create")}
                </Button>
              </div>
            </FieldGroup>
            <FieldDescription>
              {t("Use {{var.key}} in shell commands and HTTP fields.")}
            </FieldDescription>
            <ScrollArea className="h-56 rounded-lg border">
              <div className="space-y-2 p-2">
                {vars.length === 0 ? (
                  <Empty className="border-0 p-6">
                    <EmptyHeader>
                      <EmptyMedia variant="icon">
                        <Inbox />
                      </EmptyMedia>
                      <EmptyTitle>{t("No variables")}</EmptyTitle>
                    </EmptyHeader>
                  </Empty>
                ) : (
                  vars.map((v) => (
                    <div
                      key={v.key}
                      className="flex items-center justify-between gap-2 rounded-md border px-2.5 py-2"
                    >
                      <div className="flex min-w-0 items-center gap-2">
                        <code className="font-mono text-xs">{v.key}</code>
                        {v.is_secret && <Badge variant="secondary">{t("Secret")}</Badge>}
                      </div>
                      <div className="flex min-w-0 items-center gap-2">
                        <code className="truncate font-mono text-xs text-muted-foreground">
                          {v.is_secret ? "••••••" : v.value}
                        </code>
                        <Button
                          size="icon-sm"
                          variant="ghost"
                          title={t("Delete")}
                          onClick={async () => {
                            try {
                              await deleteVar(v.key);
                              setVars(await listVars());
                            } catch (e) {
                              toast.error(e instanceof Error ? e.message : String(e));
                            }
                          }}
                        >
                          <Trash2 className="text-destructive" />
                        </Button>
                      </div>
                    </div>
                  ))
                )}
              </div>
            </ScrollArea>
          </TabsContent>

          <TabsContent value="sessions" className="space-y-2">
            <p className="text-xs text-muted-foreground">{t("Active login sessions")}</p>
            <ScrollArea className="h-64 rounded-lg border">
              <div className="space-y-2 p-2">
                {sessions.length === 0 ? (
                  <Empty className="border-0 p-6">
                    <EmptyHeader>
                      <EmptyMedia variant="icon">
                        <Inbox />
                      </EmptyMedia>
                      <EmptyTitle>{t("No active sessions")}</EmptyTitle>
                    </EmptyHeader>
                  </Empty>
                ) : (
                  sessions.map((s) => {
                    const expired = new Date(s.expires_at).getTime() < Date.now();
                    return (
                      <div
                        key={s.token_hash}
                        className={`flex items-center justify-between gap-2 rounded-md border px-2.5 py-2 ${expired ? "opacity-50" : ""}`}
                      >
                        <div className="min-w-0">
                          <code className="font-mono text-xs">{s.token_hash.slice(0, 12)}…</code>
                          <p className="text-[10px] text-muted-foreground tabular-nums">
                            {expired ? t("Expired") : `${t("Expires")} ${timeAgo(s.expires_at)}`}
                          </p>
                        </div>
                        <Button
                          size="icon-sm"
                          variant="ghost"
                          disabled={expired}
                          title={t("Revoke")}
                          onClick={async () => {
                            try {
                              await revokeSession(s.token_hash);
                              setSessions(await listSessions());
                            } catch (e) {
                              toast.error(e instanceof Error ? e.message : String(e));
                            }
                          }}
                        >
                          <Trash2 className="text-destructive" />
                        </Button>
                      </div>
                    );
                  })
                )}
              </div>
            </ScrollArea>
          </TabsContent>

          <TabsContent value="audit" className="space-y-2">
            <ScrollArea className="h-64 rounded-lg border">
              <div className="space-y-2 p-2">
                {audit.length === 0 ? (
                  <Empty className="border-0 p-6">
                    <EmptyHeader>
                      <EmptyMedia variant="icon">
                        <Inbox />
                      </EmptyMedia>
                      <EmptyTitle>{t("No audit entries")}</EmptyTitle>
                      <EmptyDescription>
                        {t("Actions will appear here as you use the app.")}
                      </EmptyDescription>
                    </EmptyHeader>
                  </Empty>
                ) : (
                  audit.map((a, i) => (
                    <div
                      key={i}
                      className="flex items-center justify-between gap-2 rounded-md border px-2.5 py-2 text-xs"
                    >
                      <span className="font-medium">{t(a.action)}</span>
                      <span className="max-w-[45%] truncate text-muted-foreground">
                        {a.summary}
                      </span>
                      <span className="whitespace-nowrap text-muted-foreground/70 tabular-nums">
                        {timeAgo(a.ts)}
                      </span>
                    </div>
                  ))
                )}
              </div>
            </ScrollArea>
          </TabsContent>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
