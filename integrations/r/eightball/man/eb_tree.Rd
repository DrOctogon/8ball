\name{eb_tree}
\alias{eb_tree}
\title{Decision tree rollback}
\description{
Runs \code{8ball tree}: rolls the model's \code{decision_tree} back to the optimal policy, with
break-even probabilities and the value of information.
}
\usage{
eb_tree(model, trials = NULL, seed = NULL)
}
\arguments{
  \item{model}{Path to a \code{.8ball.yaml} file, or YAML text.}
  \item{trials}{Trials for payoffs or probabilities that read simulated model values.}
  \item{seed}{Random seed.}
}
\value{
A list: \code{value} (the root's value), \code{policy} (a data frame of \code{node} and
\code{option}), \code{nodes} (name, type, value, probability, on the optimal path, best option),
\code{evpi} and \code{raw} (including break-even \code{sensitivity}).
}
\examples{
\dontrun{
eb_tree("templates/product-launch-decision-tree.8ball.yaml")$policy
}
}
