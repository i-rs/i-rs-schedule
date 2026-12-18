import { useCallback, useEffect, useRef, useState } from "react";
import { listExecutions, type TaskExecution } from "@/api";

export const EXECUTION_PAGE_SIZE = 20;

interface UseExecutionFeedOptions {
  taskId?: string;
  status?: string;
  pageSize?: number;
}

/**
 * 游标分页的执行记录流:首次/筛选变化从第一页重置;
 * refresh 合并最新一页(供事件刷新),loadMore 按 next_cursor 追加下一页。
 */
export function useExecutionFeed({
  taskId,
  status,
  pageSize = EXECUTION_PAGE_SIZE,
}: UseExecutionFeedOptions) {
  const [items, setItems] = useState<TaskExecution[]>([]);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [hasMore, setHasMore] = useState(false);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<Error | null>(null);
  const generation = useRef(0);
  const loadedMore = useRef(false);
  const statusParam = !status || status === "all" ? undefined : status;

  useEffect(() => {
    generation.current += 1;
    const gen = generation.current;
    loadedMore.current = false;
    setItems([]);
    setNextCursor(null);
    setHasMore(false);
    setLoading(true);
    setRefreshing(false);
    setLoadingMore(false);
    setError(null);
    listExecutions({ taskId, status: statusParam, limit: pageSize })
      .then((page) => {
        if (gen !== generation.current) return;
        setItems(page.items);
        setNextCursor(page.next_cursor);
        setHasMore(page.has_more);
      })
      .catch((e) => {
        if (gen !== generation.current) return;
        setError(e instanceof Error ? e : new Error(String(e)));
      })
      .finally(() => {
        if (gen === generation.current) setLoading(false);
      });
  }, [taskId, statusParam, pageSize]);

  /** 后台刷新第一页;已加载多页时保留旧记录并去重合并。 */
  const refresh = useCallback(async () => {
    const gen = generation.current;
    setRefreshing(true);
    try {
      const page = await listExecutions({ taskId, status: statusParam, limit: pageSize });
      if (gen !== generation.current) return;
      if (!loadedMore.current) {
        setItems(page.items);
        setNextCursor(page.next_cursor);
        setHasMore(page.has_more);
      } else {
        const firstIds = new Set(page.items.map((item) => item.id));
        setItems((prev) => [...page.items, ...prev.filter((item) => !firstIds.has(item.id))]);
      }
      setError(null);
    } catch (e) {
      if (gen === generation.current) {
        setError(e instanceof Error ? e : new Error(String(e)));
      }
    } finally {
      if (gen === generation.current) setRefreshing(false);
    }
  }, [taskId, statusParam, pageSize]);

  /** 从第一页重新加载(清空已翻页数据),用于手动刷新或执行结束。 */
  const reload = useCallback(async () => {
    const gen = generation.current;
    loadedMore.current = false;
    setLoading(true);
    setError(null);
    try {
      const page = await listExecutions({ taskId, status: statusParam, limit: pageSize });
      if (gen !== generation.current) return;
      setItems(page.items);
      setNextCursor(page.next_cursor);
      setHasMore(page.has_more);
    } catch (e) {
      if (gen === generation.current) {
        setError(e instanceof Error ? e : new Error(String(e)));
      }
    } finally {
      if (gen === generation.current) setLoading(false);
    }
  }, [taskId, statusParam, pageSize]);

  const loadMore = useCallback(async () => {
    if (loading || loadingMore || refreshing || !hasMore || !nextCursor) return;
    const gen = generation.current;
    const cursor = nextCursor;
    setLoadingMore(true);
    try {
      const page = await listExecutions({ taskId, status: statusParam, limit: pageSize, cursor });
      if (gen !== generation.current) return;
      loadedMore.current = true;
      setItems((prev) => {
        const seen = new Set(prev.map((item) => item.id));
        return [...prev, ...page.items.filter((item) => !seen.has(item.id))];
      });
      setNextCursor(page.next_cursor);
      setHasMore(page.has_more);
      setError(null);
    } catch (e) {
      if (gen === generation.current) {
        setError(e instanceof Error ? e : new Error(String(e)));
      }
    } finally {
      if (gen === generation.current) setLoadingMore(false);
    }
  }, [taskId, statusParam, pageSize, loading, loadingMore, refreshing, hasMore, nextCursor]);

  return {
    items,
    hasMore,
    loading,
    refreshing,
    loadingMore,
    error,
    loadMore,
    refresh,
    reload,
  };
}
