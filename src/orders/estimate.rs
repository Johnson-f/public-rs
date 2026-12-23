use crate::{
    client::PublicClient,
    error::Result,
    orders::{MultiLegEstimate, MultiLegOrder, OrderEstimate, OrderRequest},
};

impl PublicClient {
    /// Shows what an order would probably cost. Nothing is bought or sold.
    /// Automatic exits aren't part of the estimate.
    pub async fn estimate_order(&self, order: &OrderRequest) -> Result<OrderEstimate> {
        self.estimate(order, true).await
    }

    /// Like [`estimate_order`](Self::estimate_order), but doesn't check whether
    /// your account could afford or place it.
    pub async fn estimate_order_what_if(&self, order: &OrderRequest) -> Result<OrderEstimate> {
        self.estimate(order, false).await
    }

    async fn estimate(&self, order: &OrderRequest, check_account: bool) -> Result<OrderEstimate> {
        let account = self.account()?;
        order.check()?;
        let path = [
            "userapigateway",
            "trading",
            account,
            "preflight",
            "single-leg",
        ];
        self.post_lookup(&path, order.estimate_json(check_account))
            .await
    }

    /// Shows what an order with several parts would probably cost.
    pub async fn estimate_multileg_order(&self, order: &MultiLegOrder) -> Result<MultiLegEstimate> {
        self.estimate_multileg(order, true).await
    }

    /// Like [`estimate_multileg_order`](Self::estimate_multileg_order), but
    /// doesn't check whether your account could afford or place it.
    pub async fn estimate_multileg_order_what_if(
        &self,
        order: &MultiLegOrder,
    ) -> Result<MultiLegEstimate> {
        self.estimate_multileg(order, false).await
    }

    async fn estimate_multileg(
        &self,
        order: &MultiLegOrder,
        check_account: bool,
    ) -> Result<MultiLegEstimate> {
        let account = self.account()?;
        order.check()?;
        let path = [
            "userapigateway",
            "trading",
            account,
            "preflight",
            "multi-leg",
        ];
        self.post_lookup(&path, order.estimate_json(check_account))
            .await
    }
}
