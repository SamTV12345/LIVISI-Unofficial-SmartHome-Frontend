import {Component, ReactNode} from "react";
import {i18next} from "@/language/i18n";

type AppErrorBoundaryProps = {
    children: ReactNode
}

type AppErrorBoundaryState = {
    hasError: boolean
}

export class AppErrorBoundary extends Component<AppErrorBoundaryProps, AppErrorBoundaryState> {
    constructor(props: AppErrorBoundaryProps) {
        super(props);
        this.state = {hasError: false};
    }

    static getDerivedStateFromError(): AppErrorBoundaryState {
        return {hasError: true};
    }

    render() {
        if (this.state.hasError) {
            return (
                <div className="p-6">
                    <div className="rounded-xl border border-alarm bg-alarm p-4 text-sm text-alarm-text">
                        {i18next.t("ui_new.app_error.unexpected")}
                    </div>
                </div>
            );
        }

        return this.props.children;
    }
}
