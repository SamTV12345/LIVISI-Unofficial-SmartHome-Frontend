import {MutationCache, QueryClient} from "@tanstack/react-query";
import {showFailure} from "@/lib/api/failure";

declare module "@tanstack/react-query" {
    interface Register {
        mutationMeta: {
            /** What did not work, as the title of the toast; `false` when the page tells it itself or nobody has to know. */
            failed?: string | false
        }
    }
}

export const queryClient = new QueryClient({
    // The one place where a failed change is reported, so that no page can forget the reason.
    mutationCache: new MutationCache({
        onError: (error, _variables, _onMutateResult, mutation) => {
            const failed = mutation.meta?.failed;
            if (failed !== false) showFailure(failed, error);
        }
    }),
    defaultOptions: {
        queries: {
            staleTime: 30_000,
            gcTime: 5 * 60_000,
            refetchOnWindowFocus: false,
            retry: 1
        }
    }
});
