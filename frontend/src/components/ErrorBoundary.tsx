import { Component, type ReactNode } from "react";
import { AlertTriangle, RotateCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { t } from "@/lib/i18n";

interface Props {
  children: ReactNode;
}

interface State {
  error: Error | null;
}

/** 捕获子树渲染异常,显示友好错误页而非白屏。 */
export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error) {
    console.error("Unhandled render error:", error);
  }

  render() {
    if (this.state.error) {
      return (
        <div className="flex flex-col items-center justify-center py-24 gap-4 text-muted-foreground">
          <span className="flex h-12 w-12 items-center justify-center rounded-full bg-destructive/10">
            <AlertTriangle className="h-6 w-6 text-destructive" />
          </span>
          <div className="text-center">
            <p className="text-sm font-medium text-foreground">{t("Something went wrong")}</p>
            <p className="text-xs mt-1 max-w-sm break-all text-muted-foreground/70">
              {this.state.error.message}
            </p>
          </div>
          <Button variant="outline" size="sm" onClick={() => this.setState({ error: null })}>
            <RotateCw /> {t("Try again")}
          </Button>
        </div>
      );
    }
    return this.props.children;
  }
}
